#pragma once

#include <QString>
#include <QStringList>
#include <QVariantList>

// Native C++20 TTML, QRC, and LRC/Enhanced LRC lyrics parsers:
// Parses Apple Music / AMLL / LyricsFlow / Paxsenix / Better Lyrics TTML
// (word-level spans, duet ttm:agent, folded x-bg background vocals, head credits),
// QQ Music QRC (XML-wrapped and raw), and standard / Enhanced LRC into the
// QVariantList schema consumed by LyricsSpringEngine and LyricLineItem.
class LyricsParser
{
public:
    struct LyricsCredits {
        QStringList writers;
        QStringList syncers;
        QString syncerUrl;
        QStringList providers;
        QString providerUrl;
        QStringList uploaders;
        QString uploaderUrl;
    };

    static bool isTimedTtml(const QString &text);
    static QString detectFormat(const QString &text, const QString &formatHint = QString());

    static QVariantList parseLyrics(const QString &text,
                                    const QString &formatHint = QString(),
                                    LyricsCredits *creditsOut = nullptr);
    static QVariantList parseTtml(const QString &text, LyricsCredits *creditsOut = nullptr);
    static QVariantList parseQrc(const QString &text);
    static QVariantList parseLrc(const QString &text);

    static QString sourceDisplayName(const QString &source);
    static QString sourceProviderUrl(const QString &source);
    static void appendCreditLines(QVariantList &lines, const LyricsCredits &credits);
};
