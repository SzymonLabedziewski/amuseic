#include "yourlyrics_bridge.h"

#include "lyrics/lyriclineitem.h"

#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QUrl>
#include <QVariantMap>
#include <QtDebug>

YourLyricsColumnHost::YourLyricsColumnHost(QQuickItem *parent)
    : QQuickItem(parent)
{
    QQmlEngine::setObjectOwnership(&m_engine, QQmlEngine::CppOwnership);
    connect(&m_engine, &LyricsSpringEngine::scrollingChanged,
            this, &YourLyricsColumnHost::userScrollingChanged);
    connect(&m_engine, &LyricsSpringEngine::lineBlurChanged,
            this, &YourLyricsColumnHost::lineBlurChanged);
}

YourLyricsColumnHost::~YourLyricsColumnHost()
{
    // Destroy the QML LyricsColumn subtree before m_engine is destroyed.
    if (m_column) {
        m_column->setParentItem(nullptr);
        delete m_column.data();
        m_column.clear();
    }
    delete m_childCtx;
    m_childCtx = nullptr;
}

void YourLyricsColumnHost::setNowPlaying(const QVariant &v)
{
    if (m_nowPlaying == v)
        return;
    m_nowPlaying = v;
    if (m_column)
        m_column->setProperty("nowPlaying", m_nowPlaying);
    emit nowPlayingChanged();
    ensureColumnCreated();
}

void YourLyricsColumnHost::setTheme(const QVariant &v)
{
    if (m_theme == v)
        return;
    m_theme = v;
    if (m_column)
        m_column->setProperty("theme", m_theme);
    emit themeChanged();
    ensureColumnCreated();
}

void YourLyricsColumnHost::setAppSettings(QObject *settings)
{
    if (m_appSettings.data() == settings)
        return;
    m_appSettings = settings;
    if (m_childCtx)
        m_childCtx->setContextProperty(QStringLiteral("appSettings"), m_appSettings.data());
    emit appSettingsChanged();
    ensureColumnCreated();
}

void YourLyricsColumnHost::setWindowWidth(qreal w)
{
    if (qFuzzyCompare(m_windowWidth, w))
        return;
    m_windowWidth = w;
    if (m_column)
        m_column->setProperty("windowWidth", m_windowWidth);
    emit windowWidthChanged();
}

void YourLyricsColumnHost::setWindowHeight(qreal h)
{
    if (qFuzzyCompare(m_windowHeight, h))
        return;
    m_windowHeight = h;
    if (m_column)
        m_column->setProperty("windowHeight", m_windowHeight);
    emit windowHeightChanged();
}

void YourLyricsColumnHost::setShowPronunciation(bool show)
{
    if (m_showPronunciation == show)
        return;
    m_showPronunciation = show;
    if (m_column)
        m_column->setProperty("showPronunciation", m_showPronunciation);
    emit showPronunciationChanged();
}

void YourLyricsColumnHost::setShowTranslation(bool show)
{
    if (m_showTranslation == show)
        return;
    m_showTranslation = show;
    if (m_column)
        m_column->setProperty("showTranslation", m_showTranslation);
    emit showTranslationChanged();
}

void YourLyricsColumnHost::setLineBlur(bool enabled)
{
    m_engine.setLineBlur(enabled);
}

void YourLyricsColumnHost::forceScrollToActive()
{
    m_engine.endManualScroll();
}

void YourLyricsColumnHost::syncPlayback(double positionSec, bool playing, bool forceSeek)
{
    m_engine.updatePlayback(positionSec, playing, forceSeek);
}

void YourLyricsColumnHost::stepOffscreen(double positionSec, bool playing)
{
    if (playing || m_engine.running())
        m_engine.step(positionSec, playing);
}

void YourLyricsColumnHost::componentComplete()
{
    QQuickItem::componentComplete();
    ensureColumnCreated();
}

void YourLyricsColumnHost::geometryChange(const QRectF &newGeometry, const QRectF &oldGeometry)
{
    QQuickItem::geometryChange(newGeometry, oldGeometry);
    if (m_column) {
        m_column->setPosition(QPointF(0.0, 0.0));
        m_column->setSize(newGeometry.size());
    } else if (newGeometry.width() >= 40.0 && newGeometry.height() >= 40.0) {
        ensureColumnCreated();
    }
}

void YourLyricsColumnHost::ensureColumnCreated()
{
    if (m_column || !isComponentComplete())
        return;
    if (width() < 40.0 || height() < 40.0)
        return;
    if (!m_nowPlaying.isValid() || m_nowPlaying.isNull()
        || !m_theme.isValid() || m_theme.isNull()
        || !m_appSettings)
        return;

    QQmlContext *parentCtx = qmlContext(this);
    QQmlEngine *engine = qmlEngine(this);
    if (!parentCtx || !engine)
        return;

    if (!m_childCtx) {
        m_childCtx = new QQmlContext(parentCtx, this);
        m_childCtx->setContextProperty(QStringLiteral("lyricsEngine"), &m_engine);
        m_childCtx->setContextProperty(QStringLiteral("appSettings"), m_appSettings.data());
    }

    QQmlComponent component(engine, QUrl(QStringLiteral("qrc:/yourlyrics_qt/qml/LyricsColumn.qml")));
    if (component.isError()) {
        qWarning() << "[amuseic-lyrics] Failed to load official LyricsColumn.qml:" << component.errorString();
        return;
    }

    QVariantMap initialProps;
    initialProps.insert(QStringLiteral("width"), width());
    initialProps.insert(QStringLiteral("height"), height());
    initialProps.insert(QStringLiteral("nowPlaying"), m_nowPlaying);
    initialProps.insert(QStringLiteral("theme"), m_theme);
    initialProps.insert(QStringLiteral("windowWidth"), m_windowWidth);
    initialProps.insert(QStringLiteral("windowHeight"), m_windowHeight);
    initialProps.insert(QStringLiteral("showPronunciation"), m_showPronunciation);
    initialProps.insert(QStringLiteral("showTranslation"), m_showTranslation);

    QObject *obj = component.createWithInitialProperties(initialProps, m_childCtx);
    if (!obj) {
        qWarning() << "[amuseic-lyrics] Failed to instantiate official LyricsColumn.qml:" << component.errorString();
        return;
    }

    auto *item = qobject_cast<QQuickItem *>(obj);
    if (!item) {
        delete obj;
        return;
    }

    item->setParent(this);
    item->setParentItem(this);
    item->setPosition(QPointF(0.0, 0.0));
    item->setSize(QSizeF(width(), height()));
    m_column = item;
    emit columnItemChanged();
}

void amuseic_lyrics_register_yourlyrics_types()
{
    // Register unmodified upstream type under its exact expected module URI.
    qmlRegisterType<LyricLineItem>("YourLyrics", 1, 0, "LyricLineItem");
    qmlRegisterType<YourLyricsColumnHost>(
        "com.amuseic.lyrics.rhi", 1, 0, "YourLyricsColumnHost");
}
