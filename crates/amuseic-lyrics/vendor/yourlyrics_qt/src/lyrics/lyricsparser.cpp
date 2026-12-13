#include "lyricsparser.h"

#include <QHash>
#include <QRegularExpression>
#include <QVariantMap>
#include <QVector>
#include <QXmlStreamReader>

#include <algorithm>
#include <cmath>
#include <memory>
#include <optional>

namespace {

struct ParsedWord {
    double time = 0.0;
    double end = -1.0; // <= time means unset
    QString text;
};

struct ParsedLine {
    double time = 0.0;
    bool hasEnd = false;
    double end = 0.0;
    bool hasLeadEnd = false;
    double leadEnd = 0.0;
    QString text;
    QVector<ParsedWord> words;
    QString backgroundText;
    QVector<ParsedWord> backgroundWords;
    bool backgroundBefore = false;
    bool isBackground = false;
    int order = 0;
    QString voice;
    QString pronunciation;
    QVector<ParsedWord> pronunciationWords;
    QString translation;
};

QString stripBom(const QString &text)
{
    if (!text.isEmpty() && text.at(0) == QChar(0xFEFF))
        return text.mid(1);
    return text;
}

QString collapseSpaces(const QString &value)
{
    static const QRegularExpression re(QStringLiteral("\\s+"));
    QString out = value;
    out.replace(re, QStringLiteral(" "));
    return out;
}

bool hasNonLatinLetters(const QString &s)
{
    for (QChar ch : s) {
        if (ch.isLetter() && ch.unicode() > 0x024Fu)
            return true;
    }
    return false;
}

bool isAsciiEnglishText(const QString &s)
{
    bool hasAsciiLetter = false;
    for (QChar ch : s) {
        if (ch.isLetter()) {
            if (ch.unicode() > 0x7Fu)
                return false;
            hasAsciiLetter = true;
        }
    }
    return hasAsciiLetter;
}

QString normalizeAnnotationCompare(const QString &s)
{
    QString out;
    out.reserve(s.size());
    for (QChar ch : s) {
        if (ch.isLetterOrNumber())
            out.append(ch.toLower());
    }
    return out;
}

QString stripOuterParens(const QString &value)
{
    static const QRegularExpression leadRe(QStringLiteral("^[\\(\uFF08]+"));
    static const QRegularExpression trailRe(QStringLiteral("[\\)\uFF09]+$"));
    QString out = value.trimmed();
    out.remove(leadRe);
    out.remove(trailRe);
    return out.trimmed();
}

void stripWordListOuterParens(QVector<ParsedWord> &words)
{
    if (words.isEmpty())
        return;
    static const QRegularExpression leadRe(QStringLiteral("^[\\(\uFF08]+"));
    static const QRegularExpression trailRe(QStringLiteral("[\\)\uFF09]+$"));
    static const QRegularExpression leadSpaceRe(QStringLiteral("^\\s+"));
    static const QRegularExpression trailSpaceRe(QStringLiteral("\\s+$"));

    words.first().text.remove(leadRe);
    words.first().text.remove(leadSpaceRe);
    words.last().text.remove(trailRe);
    words.last().text.remove(trailSpaceRe);

    words.erase(
        std::remove_if(words.begin(), words.end(), [](const ParsedWord &w) {
            return w.text.isEmpty();
        }),
        words.end());
}

std::optional<double> parseTimestamp(const QString &body)
{
    static const QRegularExpression intRe(QStringLiteral("^\\d+$"));
    static const QRegularExpression decRe(QStringLiteral("^\\d+(?:\\.\\d+)?$"));

    const QStringList fields = body.split(QLatin1Char(':'));
    if (fields.size() == 2) {
        if (!intRe.match(fields[0]).hasMatch() || !decRe.match(fields[1]).hasMatch())
            return std::nullopt;
        return fields[0].toDouble() * 60.0 + fields[1].toDouble();
    }
    if (fields.size() == 3) {
        if (!intRe.match(fields[0]).hasMatch()
            || !intRe.match(fields[1]).hasMatch()
            || !decRe.match(fields[2]).hasMatch()) {
            return std::nullopt;
        }
        return fields[0].toDouble() * 3600.0
            + fields[1].toDouble() * 60.0
            + fields[2].toDouble();
    }
    return std::nullopt;
}

std::optional<double> parseTtmlTimestamp(const QString &value)
{
    const QString source = value.trimmed();
    if (source.isEmpty())
        return std::nullopt;

    static const QRegularExpression offsetRe(
        QStringLiteral("^(\\d+(?:\\.\\d+)?)(h|ms|m|s)$"),
        QRegularExpression::CaseInsensitiveOption);
    const QRegularExpressionMatch offset = offsetRe.match(source);
    if (offset.hasMatch()) {
        const double amount = offset.captured(1).toDouble();
        const QString unit = offset.captured(2).toLower();
        if (unit == QLatin1String("h"))
            return amount * 3600.0;
        if (unit == QLatin1String("m"))
            return amount * 60.0;
        if (unit == QLatin1String("s"))
            return amount;
        return amount / 1000.0;
    }

    static const QRegularExpression intRe(QStringLiteral("^\\d+$"));
    static const QRegularExpression decRe(QStringLiteral("^\\d+(?:\\.\\d+)?$"));

    const QStringList fields = source.split(QLatin1Char(':'));
    if (fields.size() == 1) {
        return decRe.match(fields[0]).hasMatch()
            ? std::optional<double>(fields[0].toDouble())
            : std::nullopt;
    }
    if (fields.size() == 2) {
        if (!intRe.match(fields[0]).hasMatch() || !decRe.match(fields[1]).hasMatch())
            return std::nullopt;
        return fields[0].toDouble() * 60.0 + fields[1].toDouble();
    }
    if (fields.size() == 3) {
        if (!intRe.match(fields[0]).hasMatch()
            || !intRe.match(fields[1]).hasMatch()
            || !decRe.match(fields[2]).hasMatch()) {
            return std::nullopt;
        }
        return fields[0].toDouble() * 3600.0
            + fields[1].toDouble() * 60.0
            + fields[2].toDouble();
    }
    return std::nullopt;
}

// Lightweight DOM built via QXmlStreamReader so we retain exact parent/child
// and whitespace-text semantics without requiring Qt6::Xml.
struct XmlAttr {
    QString localName;
    QString qualifiedName;
    QString namespaceUri;
    QString value;
};

struct XmlNode {
    bool isText = false;
    QString localName;
    QString text;
    QVector<XmlAttr> attrs;
    XmlNode *parent = nullptr;
    std::vector<std::unique_ptr<XmlNode>> children;

    QString attr(const QString &name) const
    {
        for (const auto &a : attrs) {
            if (a.qualifiedName == name || a.localName == name)
                return a.value;
        }
        return QString();
    }

    QString ttmlRole() const
    {
        for (const auto &a : attrs) {
            if (a.localName == QLatin1String("role")
                && (a.namespaceUri == QLatin1String("http://www.w3.org/ns/ttml#metadata")
                    || a.qualifiedName == QLatin1String("ttm:role"))) {
                return a.value;
            }
        }
        return QString();
    }

    QString ttmlKey() const
    {
        for (const auto &a : attrs) {
            if (a.qualifiedName == QLatin1String("itunes:key")
                || (a.localName == QLatin1String("key")
                    && a.namespaceUri == QLatin1String("http://music.apple.com/lyric-ttml-internal"))) {
                return a.value.trimmed();
            }
        }
        return QString();
    }

    QString ttmlAgent() const
    {
        for (const XmlNode *cur = this; cur != nullptr; cur = cur->parent) {
            if (cur->isText)
                continue;
            for (const auto &a : cur->attrs) {
                if (a.localName == QLatin1String("agent"))
                    return a.value;
            }
        }
        return QString();
    }
};

std::unique_ptr<XmlNode> parseXmlDom(const QString &xml)
{
    QXmlStreamReader reader(xml);
    auto root = std::make_unique<XmlNode>();
    XmlNode *current = root.get();

    while (!reader.atEnd()) {
        const auto token = reader.readNext();
        if (token == QXmlStreamReader::StartElement) {
            auto elem = std::make_unique<XmlNode>();
            elem->isText = false;
            elem->localName = reader.name().toString();
            elem->parent = current;
            const auto attributes = reader.attributes();
            elem->attrs.reserve(attributes.size());
            for (const auto &a : attributes) {
                elem->attrs.push_back({
                    a.name().toString(),
                    a.qualifiedName().toString(),
                    a.namespaceUri().toString(),
                    a.value().toString(),
                });
            }
            XmlNode *ptr = elem.get();
            current->children.push_back(std::move(elem));
            current = ptr;
        } else if (token == QXmlStreamReader::Characters) {
            const QString txt = reader.text().toString();
            if (!txt.isEmpty()) {
                auto textNode = std::make_unique<XmlNode>();
                textNode->isText = true;
                textNode->text = txt;
                textNode->parent = current;
                current->children.push_back(std::move(textNode));
            }
        } else if (token == QXmlStreamReader::EndElement) {
            if (current->parent)
                current = current->parent;
        }
    }

    if (reader.hasError())
        return nullptr;

    for (auto &child : root->children) {
        if (!child->isText) {
            child->parent = nullptr;
            return std::move(child);
        }
    }
    return nullptr;
}

void collectElementsByLocalName(const XmlNode *node, const QString &localName, QVector<const XmlNode *> &out)
{
    if (!node || node->isText)
        return;
    if (node->localName == localName)
        out.push_back(node);
    for (const auto &child : node->children)
        collectElementsByLocalName(child.get(), localName, out);
}

QString collectPlainText(const XmlNode *node)
{
    if (!node)
        return QString();
    if (node->isText)
        return node->text;
    QString out;
    for (const auto &child : node->children)
        out += collectPlainText(child.get());
    return out;
}

bool hasChildElements(const XmlNode *node)
{
    if (!node)
        return false;
    for (const auto &child : node->children) {
        if (!child->isText)
            return true;
    }
    return false;
}

void collectAllElements(const XmlNode *node, QVector<const XmlNode *> &out)
{
    if (!node || node->isText)
        return;
    for (const auto &child : node->children) {
        if (!child->isText) {
            out.push_back(child.get());
            collectAllElements(child.get(), out);
        }
    }
}

// Extract songwriter/syncer credits from TTML metadata.
LyricsParser::LyricsCredits extractTtmlCredits(const XmlNode *doc)
{
    LyricsParser::LyricsCredits credits;
    if (!doc)
        return credits;

    QVector<const XmlNode *> heads;
    collectElementsByLocalName(doc, QStringLiteral("head"), heads);
    if (heads.isEmpty())
        return credits;

    QVector<const XmlNode *> nodes;
    collectAllElements(heads.first(), nodes);

    static const QRegularExpression writerNameRe(
        QStringLiteral("^(?:songwriters?|writers?|composers?|lyricists?)$"));
    static const QRegularExpression writerKeyRe(
        QStringLiteral("^(?:songwriters?|writers?|composers?|lyricists?|writtenby)$"));
    static const QRegularExpression syncerKeyRe(
        QStringLiteral("^(?:ttmlauthor|lyricsauthor|syncedby)$"));
    static const QRegularExpression splitRe(QStringLiteral("[;\\n]"));

    for (const XmlNode *node : nodes) {
        const QString name = node->localName.toLower();
        QString key = node->attr(QStringLiteral("key")).toLower();
        if (key.isEmpty())
            key = node->attr(QStringLiteral("name")).toLower();
        const bool writer = writerNameRe.match(name).hasMatch() || writerKeyRe.match(key).hasMatch();
        const bool syncer = syncerKeyRe.match(key).hasMatch();
        if (!writer && !syncer)
            continue;
        if (hasChildElements(node) && name != QLatin1String("meta"))
            continue;
        QString value = node->attr(QStringLiteral("value"));
        if (value.isEmpty())
            value = collectPlainText(node);
        for (const QString &part : value.split(splitRe)) {
            const QString cleaned = collapseSpaces(part).trimmed();
            if (cleaned.isEmpty())
                continue;
            QStringList &target = writer ? credits.writers : credits.syncers;
            if (!target.contains(cleaned))
                target.append(cleaned);
        }
    }
    return credits;
}

QString ttmlNodeText(const XmlNode *node, bool includeBackground)
{
    QString text;
    for (const auto &child : node->children) {
        if (child->isText) {
            text += child->text;
        } else {
            if (child->localName == QLatin1String("br")) {
                text += QLatin1Char(' ');
                continue;
            }
            const QString role = child->ttmlRole();
            if (role == QLatin1String("x-roman") || role == QLatin1String("x-translation"))
                continue;
            if (role == QLatin1String("x-bg")) {
                if (!includeBackground)
                    continue;
                if (!text.isEmpty() && !text.back().isSpace())
                    text += QLatin1Char(' ');
                text += ttmlNodeText(child.get(), true);
                text += QLatin1Char(' ');
            } else {
                text += ttmlNodeText(child.get(), includeBackground);
            }
        }
    }
    return text;
}

void collectTtmlBackgroundNodes(const XmlNode *node, bool inheritedBg, QVector<const XmlNode *> &out)
{
    for (const auto &child : node->children) {
        if (child->isText)
            continue;
        const bool bg = inheritedBg || child->ttmlRole() == QLatin1String("x-bg");
        if (bg) {
            out.push_back(child.get());
            continue;
        }
        collectTtmlBackgroundNodes(child.get(), false, out);
    }
}

struct TtmlSegment {
    QString text;
    std::optional<double> time;
    std::optional<double> end;
    bool word = false;
    bool background = false;
};

void collectTtmlSegments(const XmlNode *node,
                         std::optional<double> inheritedBegin,
                         std::optional<double> inheritedEnd,
                         bool explicitWord,
                         bool background,
                         QVector<TtmlSegment> &out)
{
    for (const auto &child : node->children) {
        if (child->isText) {
            if (!child->text.isEmpty()) {
                out.push_back({child->text, inheritedBegin, inheritedEnd, explicitWord, background});
            }
            continue;
        }
        if (child->localName == QLatin1String("br")) {
            out.push_back({QStringLiteral(" "), std::nullopt, std::nullopt, false, background});
            continue;
        }
        const QString role = child->ttmlRole();
        if (role == QLatin1String("x-roman") || role == QLatin1String("x-translation"))
            continue;
        const auto begin = parseTtmlTimestamp(child->attr(QStringLiteral("begin")));
        const auto end = parseTtmlTimestamp(child->attr(QStringLiteral("end")));
        const bool hasTiming = begin.has_value() || end.has_value();
        const bool childBg = background || role == QLatin1String("x-bg");
        collectTtmlSegments(
            child.get(),
            begin.has_value() ? begin : inheritedBegin,
            end.has_value() ? end : inheritedEnd,
            explicitWord || hasTiming,
            childBg,
            out);
    }
}

QVector<ParsedWord> buildTtmlWords(const QVector<TtmlSegment> &segments,
                                   bool wantBackground,
                                   std::optional<double> lineEnd)
{
    bool anyTimed = false;
    for (const auto &seg : segments) {
        if (seg.background != wantBackground)
            continue;
        if (seg.word && seg.time.has_value() && std::isfinite(*seg.time)
            && !seg.text.trimmed().isEmpty()) {
            anyTimed = true;
            break;
        }
    }
    if (!anyTimed)
        return {};

    QVector<ParsedWord> words;
    QString leading;
    for (const auto &seg : segments) {
        if (seg.background != wantBackground)
            continue;
        const QString text = collapseSpaces(seg.text);
        if (text.isEmpty())
            continue;

        if (seg.word && seg.time.has_value() && std::isfinite(*seg.time)
            && !text.trimmed().isEmpty()) {
            const double segTime = *seg.time;
            const double segEnd = (seg.end.has_value() && std::isfinite(*seg.end)) ? *seg.end : -1.0;
            if (!words.isEmpty()
                && words.last().time == segTime
                && words.last().end == segEnd) {
                words.last().text += text;
            } else {
                words.push_back({segTime, segEnd, leading + text});
            }
            leading.clear();
            continue;
        }

        if (!words.isEmpty())
            words.last().text += text;
        else
            leading += text;
    }

    if (words.isEmpty())
        return {};

    for (auto &w : words)
        w.text = collapseSpaces(w.text);

    static const QRegularExpression leadSpaceRe(QStringLiteral("^\\s+"));
    static const QRegularExpression trailSpaceRe(QStringLiteral("\\s+$"));
    words.first().text.remove(leadSpaceRe);
    words.last().text.remove(trailSpaceRe);

    words.erase(
        std::remove_if(words.begin(), words.end(), [](const ParsedWord &w) {
            return w.text.isEmpty();
        }),
        words.end());
    if (words.isEmpty())
        return {};

    for (int i = 0; i < words.size(); ++i) {
        auto &w = words[i];
        if (!(w.end > w.time)) {
            if (i + 1 < words.size() && words[i + 1].time > w.time)
                w.end = words[i + 1].time;
            else if (lineEnd.has_value() && *lineEnd > w.time)
                w.end = *lineEnd;
            else
                w.end = w.time + 0.5;
        }
    }
    return words;
}

QVector<ParsedLine> groupBackgroundLines(const QVector<ParsedLine> &lines)
{
    QVector<ParsedLine> grouped;
    grouped.reserve(lines.size());
    int previousMainIdx = -1;
    bool attached = false;

    for (const auto &line : lines) {
        if (!line.isBackground) {
            ParsedLine main = line;
            if (!main.hasLeadEnd && main.hasEnd) {
                main.hasLeadEnd = true;
                main.leadEnd = main.end;
            }
            grouped.push_back(std::move(main));
            previousMainIdx = grouped.size() - 1;
            attached = false;
            continue;
        }

        if (previousMainIdx >= 0 && !attached) {
            ParsedLine &prev = grouped[previousMainIdx];
            const QString bgText = collapseSpaces(
                !line.backgroundText.isEmpty() ? line.backgroundText : line.text).trimmed();
            if (!bgText.isEmpty()) {
                if (prev.backgroundText.isEmpty())
                    prev.backgroundText = bgText;
                else
                    prev.backgroundText += QLatin1Char(' ') + bgText;
            }
            if (!line.backgroundWords.isEmpty()) {
                for (const auto &bw : line.backgroundWords)
                    prev.backgroundWords.push_back(bw);
            }

            const double firstMain = !prev.words.isEmpty() ? prev.words.first().time : prev.time;
            const double firstBg = !line.backgroundWords.isEmpty()
                ? line.backgroundWords.first().time
                : line.time;
            if (firstBg < firstMain - 0.001)
                prev.backgroundBefore = true;

            double bgStart = line.time;
            for (const auto &bw : line.backgroundWords)
                bgStart = std::min(bgStart, bw.time);
            if (bgStart < prev.time)
                prev.time = bgStart;

            const double mainEnd = prev.hasEnd ? prev.end : prev.time;
            double bgEnd = line.hasEnd ? line.end : line.time;
            for (const auto &bw : line.backgroundWords)
                bgEnd = std::max(bgEnd, bw.end);
            if (bgEnd > mainEnd) {
                prev.hasEnd = true;
                prev.end = bgEnd;
            }
            attached = true;
            continue;
        }

        // Orphan or second consecutive background phrase: promote to normal lyric.
        ParsedLine promoted = line;
        promoted.isBackground = false;
        promoted.backgroundText.clear();
        if (promoted.words.isEmpty() && !promoted.backgroundWords.isEmpty())
            promoted.words = promoted.backgroundWords;
        promoted.backgroundWords.clear();
        grouped.push_back(std::move(promoted));
        previousMainIdx = grouped.size() - 1;
        attached = false;
    }

    return grouped;
}

void finishWordTiming(QVector<ParsedLine> &lines)
{
    for (int i = 0; i < lines.size(); ++i) {
        auto &line = lines[i];
        if (line.words.isEmpty())
            continue;
        for (int wi = 0; wi < line.words.size(); ++wi) {
            auto &w = line.words[wi];
            if (!(w.end > w.time)) {
                double nextTime = -1.0;
                if (wi + 1 < line.words.size())
                    nextTime = line.words[wi + 1].time;
                else if (line.hasEnd)
                    nextTime = line.end;
                else if (i + 1 < lines.size())
                    nextTime = lines[i + 1].time;

                w.end = (nextTime > w.time) ? nextTime : (w.time + 0.5);
            }
        }
    }
}

QVariantList wordsToVariant(const QVector<ParsedWord> &words)
{
    QVariantList out;
    out.reserve(words.size());
    for (const auto &w : words) {
        QVariantMap wm;
        wm.insert(QStringLiteral("time"), w.time);
        wm.insert(QStringLiteral("end"), w.end);
        wm.insert(QStringLiteral("text"), w.text);
        out.append(wm);
    }
    return out;
}

QVariantList linesToVariant(const QVector<ParsedLine> &lines)
{
    QVariantList out;
    out.reserve(lines.size());
    for (const auto &line : lines) {
        QVariantMap map;
        map.insert(QStringLiteral("time"), line.time);
        map.insert(QStringLiteral("text"), line.text);
        if (line.hasEnd)
            map.insert(QStringLiteral("end"), line.end);
        if (line.hasLeadEnd && (!line.hasEnd || line.leadEnd != line.end))
            map.insert(QStringLiteral("leadEnd"), line.leadEnd);
        if (!line.words.isEmpty())
            map.insert(QStringLiteral("words"), wordsToVariant(line.words));
        if (!line.backgroundText.isEmpty())
            map.insert(QStringLiteral("backgroundText"), line.backgroundText);
        if (!line.backgroundWords.isEmpty())
            map.insert(QStringLiteral("backgroundWords"), wordsToVariant(line.backgroundWords));
        if (line.backgroundBefore)
            map.insert(QStringLiteral("backgroundBefore"), true);
        if (line.isBackground)
            map.insert(QStringLiteral("isBackground"), true);
        if (!line.voice.isEmpty())
            map.insert(QStringLiteral("voice"), line.voice);
        if (!line.pronunciation.isEmpty())
            map.insert(QStringLiteral("pronunciation"), line.pronunciation);
        if (!line.pronunciationWords.isEmpty())
            map.insert(QStringLiteral("pronunciationWords"), wordsToVariant(line.pronunciationWords));
        if (!line.translation.isEmpty())
            map.insert(QStringLiteral("translation"), line.translation);
        out.append(map);
    }
    return out;
}

QString decodeXmlEntities(const QString &value)
{
    static const QRegularExpression re(
        QStringLiteral("&(#x[0-9a-f]+|#\\d+|amp|lt|gt|quot|apos);"),
        QRegularExpression::CaseInsensitiveOption);

    QString result;
    result.reserve(value.size());
    int lastPos = 0;
    auto it = re.globalMatch(value);
    while (it.hasNext()) {
        const auto m = it.next();
        result += value.mid(lastPos, m.capturedStart() - lastPos);
        const QString body = m.captured(1).toLower();
        if (body == QLatin1String("amp")) {
            result += QLatin1Char('&');
        } else if (body == QLatin1String("lt")) {
            result += QLatin1Char('<');
        } else if (body == QLatin1String("gt")) {
            result += QLatin1Char('>');
        } else if (body == QLatin1String("quot")) {
            result += QLatin1Char('"');
        } else if (body == QLatin1String("apos")) {
            result += QLatin1Char('\'');
        } else {
            bool ok = false;
            const uint code = body.startsWith(QLatin1String("#x"))
                ? body.mid(2).toUInt(&ok, 16)
                : body.mid(1).toUInt(&ok, 10);
            if (ok && code <= 0x10FFFFu) {
                const char32_t cp = static_cast<char32_t>(code);
                result += QString::fromUcs4(&cp, 1);
            } else {
                result += m.captured(0);
            }
        }
        lastPos = m.capturedEnd();
    }
    result += value.mid(lastPos);
    return result;
}

QString qrcLyricContent(const QString &text)
{
    static const QRegularExpression startRe(
        QStringLiteral("<Lyric_1\\b"),
        QRegularExpression::CaseInsensitiveOption);
    const auto sm = startRe.match(text);
    if (!sm.hasMatch())
        return QString();
    const int start = sm.capturedStart();
    const int end = text.indexOf(QLatin1String("</LyricInfo>"), start, Qt::CaseInsensitive);
    const QString section = end < 0 ? text.mid(start) : text.mid(start, end - start);

    static const QRegularExpression dblRe(
        QStringLiteral("LyricContent\\s*=\\s*\"([\\s\\S]*)\"\\s*/?>"),
        QRegularExpression::CaseInsensitiveOption);
    static const QRegularExpression sglRe(
        QStringLiteral("LyricContent\\s*=\\s*'([\\s\\S]*)'\\s*/?>"),
        QRegularExpression::CaseInsensitiveOption);

    auto m = dblRe.match(section);
    if (!m.hasMatch())
        m = sglRe.match(section);
    return m.hasMatch() ? decodeXmlEntities(m.captured(1)) : QString();
}

struct TtmlTransliteration {
    QString text;
    QVector<ParsedWord> words;
    QString bgText;
    QVector<ParsedWord> bgWords;
};

struct TtmlAnnotations {
    QHash<QString, TtmlTransliteration> transliterationByKey;
    QHash<QString, QString> translationByKey;
};

TtmlAnnotations parseTtmlAnnotations(const XmlNode *doc)
{
    TtmlAnnotations meta;
    if (!doc)
        return meta;

    QVector<const XmlNode *> translitEls;
    collectElementsByLocalName(doc, QStringLiteral("transliteration"), translitEls);
    if (!translitEls.isEmpty()) {
        const XmlNode *transEl = translitEls.first();
        QVector<const XmlNode *> textEls;
        collectElementsByLocalName(transEl, QStringLiteral("text"), textEls);
        for (const XmlNode *textEl : textEls) {
            const QString key = textEl->attr(QStringLiteral("for")).trimmed();
            if (key.isEmpty())
                continue;
            QVector<TtmlSegment> segments;
            collectTtmlSegments(textEl, std::nullopt, std::nullopt, false, false, segments);
            auto words = buildTtmlWords(segments, false, std::nullopt);
            auto bgWords = buildTtmlWords(segments, true, std::nullopt);
            stripWordListOuterParens(bgWords);

            QString fullText;
            if (!words.isEmpty()) {
                for (const auto &w : words)
                    fullText += w.text;
            } else {
                fullText = ttmlNodeText(textEl, false);
            }
            fullText = collapseSpaces(fullText).trimmed();

            QString bgText;
            if (!bgWords.isEmpty()) {
                for (const auto &w : bgWords)
                    bgText += w.text;
            } else {
                QVector<const XmlNode *> bgNodes;
                collectTtmlBackgroundNodes(textEl, false, bgNodes);
                QStringList parts;
                for (const XmlNode *bn : bgNodes)
                    parts.append(ttmlNodeText(bn, true));
                bgText = parts.join(QLatin1Char(' '));
            }
            bgText = stripOuterParens(collapseSpaces(bgText));

            if (!fullText.isEmpty() || !words.isEmpty() || !bgText.isEmpty()) {
                meta.transliterationByKey.insert(key, {
                    std::move(fullText),
                    std::move(words),
                    std::move(bgText),
                    std::move(bgWords),
                });
            }
        }
    }

    QVector<const XmlNode *> translationEls;
    collectElementsByLocalName(doc, QStringLiteral("translation"), translationEls);
    if (!translationEls.isEmpty()) {
        const XmlNode *transEl = translationEls.first();
        QVector<const XmlNode *> textEls;
        collectElementsByLocalName(transEl, QStringLiteral("text"), textEls);
        for (const XmlNode *textEl : textEls) {
            const QString key = textEl->attr(QStringLiteral("for")).trimmed();
            if (key.isEmpty())
                continue;
            QString fullText = collapseSpaces(ttmlNodeText(textEl, false)).trimmed();
            if (fullText.isEmpty())
                fullText = collapseSpaces(ttmlNodeText(textEl, true)).trimmed();
            if (!fullText.isEmpty())
                meta.translationByKey.insert(key, fullText);
        }
    }

    return meta;
}

QString collectTtmlRoleText(const XmlNode *node, const QLatin1String &targetRole)
{
    if (!node || node->isText)
        return QString();
    QStringList parts;
    for (const auto &child : node->children) {
        if (child->isText)
            continue;
        if (child->ttmlRole() == targetRole) {
            const QString t = collapseSpaces(collectPlainText(child.get())).trimmed();
            if (!t.isEmpty())
                parts.append(t);
        } else if (child->ttmlRole() != QLatin1String("x-bg")) {
            const QString nested = collectTtmlRoleText(child.get(), targetRole);
            if (!nested.isEmpty())
                parts.append(nested);
        }
    }
    return parts.join(QLatin1Char(' '));
}

} // namespace

bool LyricsParser::isTimedTtml(const QString &text)
{
    static const QRegularExpression re(
        QStringLiteral("<[^>]+\\bbegin\\s*="),
        QRegularExpression::CaseInsensitiveOption);
    return re.match(text).hasMatch();
}

QString LyricsParser::detectFormat(const QString &text, const QString &formatHint)
{
    const QString hint = formatHint.trimmed().toLower();
    if (hint == QLatin1String("ttml") || hint == QLatin1String("qrc") || hint == QLatin1String("lrc"))
        return hint;
    if (hint.endsWith(QLatin1String(".qrc")))
        return QStringLiteral("qrc");
    if (hint.endsWith(QLatin1String(".ttml")) || hint.endsWith(QLatin1String(".xml")))
        return QStringLiteral("ttml");

    const QString head = stripBom(text).trimmed();
    static const QRegularExpression qrcXmlRe(
        QStringLiteral("<QrcInfos(?:\\s|>)"),
        QRegularExpression::CaseInsensitiveOption);
    static const QRegularExpression qrcLineRe(
        QStringLiteral("^\\[\\d+,\\d+\\]"),
        QRegularExpression::MultilineOption);
    static const QRegularExpression ttRe(
        QStringLiteral("<tt(?:\\s|>)"),
        QRegularExpression::CaseInsensitiveOption);

    if (qrcXmlRe.match(head).hasMatch() || qrcLineRe.match(head).hasMatch())
        return QStringLiteral("qrc");
    if (ttRe.match(head).hasMatch())
        return QStringLiteral("ttml");
    return QStringLiteral("lrc");
}

QVariantList LyricsParser::parseLyrics(const QString &text,
                                       const QString &formatHint,
                                       LyricsCredits *creditsOut)
{
    if (creditsOut)
        *creditsOut = LyricsCredits{};
    const QString source = stripBom(text);
    if (source.trimmed().isEmpty())
        return {};
    const QString fmt = detectFormat(source, formatHint);
    if (fmt == QLatin1String("ttml"))
        return parseTtml(source, creditsOut);
    if (fmt == QLatin1String("qrc"))
        return parseQrc(source);
    return parseLrc(source);
}

QString LyricsParser::sourceDisplayName(const QString &source)
{
    const QString trimmed = source.trimmed();
    if (trimmed.isEmpty())
        return QString();
    static const QRegularExpression liriqoUnisonRe(
        QStringLiteral("^liriqo\\s*(?:\\x00B7|\\()\\s*unison\\b"),
        QRegularExpression::CaseInsensitiveOption);
    if (liriqoUnisonRe.match(trimmed).hasMatch())
        return QStringLiteral("Unison (Better Lyrics)");
    if (trimmed == QLatin1String("lyricsflow"))
        return QStringLiteral("LyricsFlow");
    if (trimmed == QLatin1String("lyricsflow-community"))
        return QStringLiteral("LyricsFlow Community");
    if (trimmed == QLatin1String("betterlyrics") || trimmed == QLatin1String("unison"))
        return QStringLiteral("Unison (Better Lyrics)");
    if (trimmed == QLatin1String("betterlyrics-qq"))
        return QStringLiteral("Better Lyrics QQ");
    if (trimmed == QLatin1String("lrclib"))
        return QStringLiteral("LRCLib");
    if (trimmed == QLatin1String("paxsenix"))
        return QStringLiteral("Paxsenix");
    if (trimmed == QLatin1String("amll-ttml-db"))
        return QStringLiteral("AMLL TTML DB");
    return trimmed;
}

QString LyricsParser::sourceProviderUrl(const QString &source)
{
    const QString trimmed = source.trimmed();
    if (trimmed.isEmpty())
        return QString();
    const QString display = sourceDisplayName(trimmed);
    if (display == QLatin1String("Unison (Better Lyrics)"))
        return QStringLiteral("https://unison.betterlyrics.org");
    static const QRegularExpression liriqoRe(
        QStringLiteral("^liriqo(?:\\s|$)"),
        QRegularExpression::CaseInsensitiveOption);
    if (liriqoRe.match(trimmed).hasMatch())
        return QStringLiteral("https://api.liriqo-alfarrizi.my.id");
    if (trimmed == QLatin1String("lyricsflow") || trimmed == QLatin1String("lyricsflow-community"))
        return QStringLiteral("https://trylyricsflow.com");
    if (trimmed == QLatin1String("betterlyrics-qq"))
        return QStringLiteral("https://betterlyrics.org");
    if (trimmed == QLatin1String("paxsenix"))
        return QStringLiteral("https://lyrics.paxsenix.org");
    if (trimmed == QLatin1String("lrclib"))
        return QStringLiteral("https://lrclib.net");
    if (trimmed == QLatin1String("amll-ttml-db"))
        return QStringLiteral("https://github.com/amll-dev/amll-ttml-db");
    return QString();
}

void LyricsParser::appendCreditLines(QVariantList &lines, const LyricsCredits &credits)
{
    if (lines.isEmpty())
        return;

    double maxTime = 0.0;
    for (const QVariant &v : lines) {
        const QVariantMap map = v.toMap();
        if (map.value(QStringLiteral("isCredit")).toBool())
            continue;
        const double t = map.value(QStringLiteral("time")).toDouble();
        const double end = map.contains(QStringLiteral("end"))
            ? map.value(QStringLiteral("end")).toDouble()
            : (t + 5.0);
        maxTime = std::max(maxTime, end > 0.0 ? end : (t + 5.0));
    }
    const double creditTime = maxTime + 0.001;

    auto pushCredit = [&](const QString &label, const QStringList &names, const QString &url) {
        if (names.isEmpty())
            return;
        QVariantMap row;
        row.insert(QStringLiteral("time"), creditTime);
        row.insert(QStringLiteral("text"), names.join(QStringLiteral(", ")));
        row.insert(QStringLiteral("creditLabel"), label);
        row.insert(QStringLiteral("isCredit"), true);
        row.insert(QStringLiteral("creditUrl"), url);
        lines.append(row);
    };

    pushCredit(QStringLiteral("Written by:"), credits.writers, QString());
    pushCredit(QStringLiteral("Lyrics from:"), credits.providers, credits.providerUrl);
    pushCredit(QStringLiteral("Synced by:"), credits.syncers, credits.syncerUrl);
    pushCredit(QStringLiteral("Uploaded by:"), credits.uploaders, credits.uploaderUrl);
}

QVariantList LyricsParser::parseTtml(const QString &text, LyricsCredits *creditsOut)
{
    auto doc = parseXmlDom(stripBom(text));
    if (!doc || doc->localName.compare(QLatin1String("tt"), Qt::CaseInsensitive) != 0)
        return {};

    if (creditsOut)
        *creditsOut = extractTtmlCredits(doc.get());

    const TtmlAnnotations ttmlMeta = parseTtmlAnnotations(doc.get());

    QVector<const XmlNode *> paragraphs;
    collectElementsByLocalName(doc.get(), QStringLiteral("p"), paragraphs);

    QVector<ParsedLine> parsed;
    parsed.reserve(paragraphs.size());

    for (int idx = 0; idx < paragraphs.size(); ++idx) {
        const XmlNode *p = paragraphs[idx];
        const auto beginOpt = parseTtmlTimestamp(p->attr(QStringLiteral("begin")));
        if (!beginOpt.has_value())
            continue;
        const double begin = *beginOpt;

        const bool paragraphBg = (p->ttmlRole() == QLatin1String("x-bg"));
        QVector<const XmlNode *> bgNodes;
        if (!paragraphBg)
            collectTtmlBackgroundNodes(p, false, bgNodes);

        const QString lyric = paragraphBg
            ? QString()
            : collapseSpaces(ttmlNodeText(p, false)).trimmed();

        QString rawBg;
        if (paragraphBg) {
            rawBg = ttmlNodeText(p, true);
        } else {
            QStringList parts;
            parts.reserve(bgNodes.size());
            for (const XmlNode *bn : bgNodes)
                parts.append(ttmlNodeText(bn, true));
            rawBg = parts.join(QLatin1Char(' '));
        }
        const QString bgText = stripOuterParens(collapseSpaces(rawBg));

        const QString displayText = !lyric.isEmpty() ? lyric : bgText;
        const bool isBg = paragraphBg || lyric.isEmpty();
        if (displayText.isEmpty())
            continue;

        auto endOpt = parseTtmlTimestamp(p->attr(QStringLiteral("end")));
        if (endOpt.has_value() && *endOpt <= begin)
            endOpt = std::nullopt;

        QVector<TtmlSegment> segments;
        collectTtmlSegments(p, std::max(0.0, begin), endOpt, false, paragraphBg, segments);

        auto words = buildTtmlWords(segments, false, endOpt);
        auto bgWords = buildTtmlWords(segments, true, endOpt);
        stripWordListOuterParens(bgWords);

        const bool bgBefore = !isBg
            && !bgWords.isEmpty()
            && !words.isEmpty()
            && bgWords.first().time < words.first().time - 0.001;

        ParsedLine line;
        line.time = std::max(0.0, begin);
        if (endOpt.has_value()) {
            line.hasEnd = true;
            line.end = std::max(0.0, *endOpt);
        }
        line.text = displayText;
        line.words = std::move(words);
        if (!isBg && !bgText.isEmpty())
            line.backgroundText = bgText;
        line.backgroundWords = std::move(bgWords);
        line.backgroundBefore = bgBefore;
        line.isBackground = isBg;
        line.order = idx;
        line.voice = p->ttmlAgent();

        const QString key = p->ttmlKey();
        if (!key.isEmpty()) {
            const auto trIt = ttmlMeta.transliterationByKey.constFind(key);
            if (trIt != ttmlMeta.transliterationByKey.constEnd()) {
                if (isBg) {
                    line.pronunciation = !trIt->bgText.isEmpty() ? trIt->bgText : trIt->text;
                    line.pronunciationWords = !trIt->bgWords.isEmpty() ? trIt->bgWords : trIt->words;
                } else {
                    line.pronunciation = trIt->text;
                    line.pronunciationWords = trIt->words;
                }
            }
            const auto tlIt = ttmlMeta.translationByKey.constFind(key);
            if (tlIt != ttmlMeta.translationByKey.constEnd())
                line.translation = *tlIt;
        }
        // Fallback for AMLL-style inline x-roman / x-translation spans inside <p>.
        if (line.pronunciation.isEmpty())
            line.pronunciation = collectTtmlRoleText(p, QLatin1String("x-roman"));
        if (line.translation.isEmpty())
            line.translation = collectTtmlRoleText(p, QLatin1String("x-translation"));

        // Never show pronunciation on pure-Latin/English lines or identical text.
        if (!line.pronunciation.isEmpty()) {
            if (!hasNonLatinLetters(line.text)
                || normalizeAnnotationCompare(line.pronunciation) == normalizeAnnotationCompare(line.text)) {
                line.pronunciation.clear();
                line.pronunciationWords.clear();
            }
        }
        // Never show translation on English lines or identical text.
        if (!line.translation.isEmpty()) {
            if (isAsciiEnglishText(line.text)
                || normalizeAnnotationCompare(line.translation) == normalizeAnnotationCompare(line.text)) {
                line.translation.clear();
            }
        }

        parsed.push_back(std::move(line));
    }

    auto grouped = groupBackgroundLines(parsed);
    std::sort(grouped.begin(), grouped.end(), [](const ParsedLine &a, const ParsedLine &b) {
        if (a.time != b.time)
            return a.time < b.time;
        return a.order < b.order;
    });

    return linesToVariant(grouped);
}

QVariantList LyricsParser::parseQrc(const QString &text)
{
    QString body = stripBom(text).trimmed();
    static const QRegularExpression qrcInfosRe(
        QStringLiteral("<QrcInfos(?:\\s|>)"),
        QRegularExpression::CaseInsensitiveOption);
    if (qrcInfosRe.match(body).hasMatch()) {
        body = qrcLyricContent(body);
        if (body.isEmpty())
            return {};
    }

    static const QRegularExpression offsetRe(
        QStringLiteral("\\[offset:([+-]?\\d+)\\]"),
        QRegularExpression::CaseInsensitiveOption);
    const auto offMatch = offsetRe.match(body);
    const double offset = offMatch.hasMatch() ? offMatch.captured(1).toDouble() / 1000.0 : 0.0;

    static const QRegularExpression lineRe(QStringLiteral("^\\[(\\d+),(\\d+)\\](.*)$"));
    static const QRegularExpression tokenRe(QStringLiteral("\\((\\d+),(\\d+)\\)"));
    static const QRegularExpression splitRe(QStringLiteral("\\r?\\n"));

    QVector<ParsedLine> lines;
    const QStringList rawLines = body.split(splitRe);
    for (int idx = 0; idx < rawLines.size(); ++idx) {
        const auto m = lineRe.match(rawLines[idx].trimmed());
        if (!m.hasMatch())
            continue;
        const double time = std::max(0.0, m.captured(1).toDouble() / 1000.0 + offset);
        const double duration = m.captured(2).toDouble() / 1000.0;
        const QString rest = m.captured(3);

        QVector<ParsedWord> words;
        int cursor = 0;
        auto it = tokenRe.globalMatch(rest);
        while (it.hasNext()) {
            const auto tm = it.next();
            const QString wordText = rest.mid(cursor, tm.capturedStart() - cursor);
            const double start = std::max(0.0, tm.captured(1).toDouble() / 1000.0 + offset);
            const double wDur = tm.captured(2).toDouble() / 1000.0;
            if (!wordText.isEmpty())
                words.push_back({start, start + wDur, wordText});
            cursor = tm.capturedEnd();
        }
        const QString tail = rest.mid(cursor);
        if (!tail.isEmpty() && !words.isEmpty())
            words.last().text += tail;

        QString fullText;
        if (!words.isEmpty()) {
            for (const auto &w : words)
                fullText += w.text;
            fullText = fullText.trimmed();
        } else {
            fullText = rest.trimmed();
        }
        if (fullText.isEmpty())
            continue;

        ParsedLine line;
        line.time = time;
        if (duration > 0.0) {
            line.hasEnd = true;
            line.end = time + duration;
        }
        line.text = fullText;
        line.words = std::move(words);
        line.order = idx;
        lines.push_back(std::move(line));
    }

    std::stable_sort(lines.begin(), lines.end(), [](const ParsedLine &a, const ParsedLine &b) {
        return a.time < b.time;
    });
    finishWordTiming(lines);
    return linesToVariant(lines);
}

QVariantList LyricsParser::parseLrc(const QString &text)
{
    const QString clean = stripBom(text);
    static const QRegularExpression offsetRe(
        QStringLiteral("\\[offset:([+-]?\\d+)\\]"),
        QRegularExpression::CaseInsensitiveOption);
    const auto offMatch = offsetRe.match(clean);
    const double offset = offMatch.hasMatch() ? offMatch.captured(1).toDouble() / 1000.0 : 0.0;

    static const QRegularExpression metaTagRe(QStringLiteral("^[a-z]+$"),
        QRegularExpression::CaseInsensitiveOption);
    static const QRegularExpression wordTagRe(
        QStringLiteral("<(\\d+:\\d+(?::\\d+)?(?:\\.\\d+)?)>"));
    static const QRegularExpression stripTagsRe(QStringLiteral("<[^>]*>"));
    static const QRegularExpression splitRe(QStringLiteral("\\r?\\n"));

    QVector<ParsedLine> lines;
    const QStringList rawLines = clean.split(splitRe);
    for (int rowIdx = 0; rowIdx < rawLines.size(); ++rowIdx) {
        const QString source = rawLines[rowIdx].trimmed();
        if (!source.startsWith(QLatin1Char('[')))
            continue;

        int index = 0;
        bool isMetadata = false;
        QVector<double> times;

        while (index < source.size() && source.at(index) == QLatin1Char('[')) {
            const int close = source.indexOf(QLatin1Char(']'), index);
            if (close < 0)
                break;
            const QString body = source.mid(index + 1, close - index - 1);

            if (index == 0) {
                const int colon = body.indexOf(QLatin1Char(':'));
                const QString tag = colon > 0 ? body.left(colon) : QString();
                if (metaTagRe.match(tag).hasMatch()) {
                    isMetadata = true;
                    break;
                }
            }

            const auto t = parseTimestamp(body);
            if (!t.has_value())
                break;
            times.push_back(*t);
            index = close + 1;
        }

        if (isMetadata || times.isEmpty())
            continue;

        const QString content = source.mid(index);
        struct WordTag {
            int pos;
            int len;
            double time;
        };
        QVector<WordTag> tags;
        auto it = wordTagRe.globalMatch(content);
        while (it.hasNext()) {
            const auto tm = it.next();
            const auto tt = parseTimestamp(tm.captured(1));
            if (tt.has_value())
                tags.push_back({static_cast<int>(tm.capturedStart()),
                                static_cast<int>(tm.capturedLength()),
                                *tt});
        }

        QString lyric = content;
        lyric.remove(stripTagsRe);
        lyric = lyric.trimmed();
        if (lyric.isEmpty())
            continue;

        for (double time : times) {
            ParsedLine line;
            line.time = std::max(0.0, time + offset);
            line.text = lyric;
            line.order = rowIdx;

            if (!tags.isEmpty()) {
                const double shift = time - times.first() + offset;
                QVector<ParsedWord> words;
                const QString prefix = content.left(tags.first().pos);
                if (!prefix.trimmed().isEmpty()) {
                    words.push_back({line.time, std::max(0.0, tags.first().time + shift), prefix});
                }
                for (int ti = 0; ti < tags.size(); ++ti) {
                    const auto &tag = tags[ti];
                    const int startPos = tag.pos + tag.len;
                    const int endPos = (ti + 1 < tags.size()) ? tags[ti + 1].pos : content.size();
                    const QString wordText = content.mid(startPos, endPos - startPos);
                    if (!wordText.isEmpty()) {
                        const double wTime = std::max(0.0, tag.time + shift);
                        const double wEnd = (ti + 1 < tags.size())
                            ? std::max(0.0, tags[ti + 1].time + shift)
                            : -1.0;
                        words.push_back({wTime, wEnd, wordText});
                    }
                }
                if (!words.isEmpty()) {
                    line.words = std::move(words);
                    const auto &last = tags.last();
                    if (content.mid(last.pos + last.len).trimmed().isEmpty()) {
                        line.hasEnd = true;
                        line.end = std::max(0.0, last.time + shift);
                    }
                }
            }
            lines.push_back(std::move(line));
        }
    }

    std::stable_sort(lines.begin(), lines.end(), [](const ParsedLine &a, const ParsedLine &b) {
        return a.time < b.time;
    });
    finishWordTiming(lines);
    return linesToVariant(lines);
}
