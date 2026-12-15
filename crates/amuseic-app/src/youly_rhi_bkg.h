#pragma once

#include <QImage>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QPointer>
#include <QQuickRhiItem>
#include <QRectF>
#include <atomic>
#include <memory>
#include <QSize>
#include <QString>
#include <QTimer>
#include <QUrl>
#include <array>

class YouLyRhiBkg : public QQuickRhiItem {
    Q_OBJECT

    Q_PROPERTY(QUrl artworkUrl READ artworkUrl WRITE setArtworkUrl NOTIFY artworkUrlChanged)
    Q_PROPERTY(QImage artworkImage READ artworkImage WRITE setArtworkImage NOTIFY artworkImageChanged)
    Q_PROPERTY(bool playing READ playing WRITE setPlaying NOTIFY paramsChanged)
    Q_PROPERTY(bool lightweight READ lightweight WRITE setLightweight NOTIFY paramsChanged)
    Q_PROPERTY(bool reducedMotion READ reducedMotion WRITE setReducedMotion NOTIFY paramsChanged)
    Q_PROPERTY(double blackScrim READ blackScrim WRITE setBlackScrim NOTIFY paramsChanged)
    Q_PROPERTY(double whiteScrim READ whiteScrim WRITE setWhiteScrim NOTIFY paramsChanged)
    Q_PROPERTY(double brightness READ brightness WRITE setBrightness NOTIFY paramsChanged)
    Q_PROPERTY(double contrast READ contrast WRITE setContrast NOTIFY paramsChanged)
    Q_PROPERTY(double saturate READ saturate WRITE setSaturate NOTIFY paramsChanged)
    Q_PROPERTY(double hueRotate READ hueRotate WRITE setHueRotate NOTIFY paramsChanged)
    Q_PROPERTY(double opacityValue READ opacityValue WRITE setOpacityValue NOTIFY paramsChanged)
    Q_PROPERTY(double blurScale READ blurScale WRITE setBlurScale NOTIFY paramsChanged)
    Q_PROPERTY(bool pinchEnabled READ pinchEnabled WRITE setPinchEnabled NOTIFY paramsChanged)
    Q_PROPERTY(double pinchStrength READ pinchStrength WRITE setPinchStrength NOTIFY paramsChanged)
    Q_PROPERTY(double meshWarpTimeScale READ meshWarpTimeScale WRITE setMeshWarpTimeScale NOTIFY paramsChanged)
    Q_PROPERTY(int presetIndex READ presetIndex WRITE setPresetIndex NOTIFY paramsChanged)

public:
    explicit YouLyRhiBkg(QQuickItem *parent = nullptr);
    ~YouLyRhiBkg() override;

    QQuickRhiItemRenderer *createRenderer() override;

    QUrl artworkUrl() const { return m_artworkUrl; }
    void setArtworkUrl(const QUrl &url);

    QImage artworkImage() const { return m_artworkImage; }
    void setArtworkImage(const QImage &img);

    bool playing() const { return m_playing; }
    void setPlaying(bool v);

    bool lightweight() const { return m_lightweight; }
    void setLightweight(bool v);

    bool reducedMotion() const { return m_reducedMotion; }
    void setReducedMotion(bool v);

    double blackScrim() const { return m_blackScrim; }
    void setBlackScrim(double v);

    double whiteScrim() const { return m_whiteScrim; }
    void setWhiteScrim(double v);

    double brightness() const { return m_brightness; }
    void setBrightness(double v);

    double contrast() const { return m_contrast; }
    void setContrast(double v);

    double saturate() const { return m_saturate; }
    void setSaturate(double v);

    double hueRotate() const { return m_hueRotate; }
    void setHueRotate(double v);

    double opacityValue() const { return m_opacityValue; }
    void setOpacityValue(double v);

    double blurScale() const { return m_blurScale; }
    void setBlurScale(double v);

    bool pinchEnabled() const { return m_pinchEnabled; }
    void setPinchEnabled(bool v);

    double pinchStrength() const { return m_pinchStrength; }
    void setPinchStrength(double v);

    double meshWarpTimeScale() const { return m_meshWarpTimeScale; }
    void setMeshWarpTimeScale(double v);

    int presetIndex() const { return m_presetIndex; }
    void setPresetIndex(int v);

    Q_INVOKABLE void setAudioEnergy(double e0, double e1, double e2, double e3);

    QImage previousArtworkImage() const { return m_previousArtworkImage; }
    quint64 artworkGeneration() const { return m_artworkGeneration; }
    bool externalAudioEnergy() const { return m_externalAudioEnergy; }
    std::array<double, 4> audioEnergy() const { return m_audioEnergy; }

signals:
    void artworkUrlChanged();
    void artworkImageChanged();
    void paramsChanged();

protected:
    void itemChange(ItemChange change, const ItemChangeData &value) override;

private:
    void decodeArtworkAsync(const QByteArray &bytes, quint64 gen);
    void syncFrameTimer();

    QUrl m_artworkUrl;
    QNetworkAccessManager m_nam;
    QPointer<QNetworkReply> m_activeReply;

    QImage m_artworkImage;
    QImage m_previousArtworkImage;
    quint64 m_artworkGeneration = 0;
    quint64 m_loadGen = 0;
    bool m_externalAudioEnergy = false;

    bool m_playing = true;
    bool m_lightweight = false;
    bool m_reducedMotion = false;
    double m_blackScrim = 0.5;
    double m_whiteScrim = 0.1;
    double m_brightness = 1.0;
    double m_contrast = 1.0;
    double m_saturate = 1.0;
    double m_hueRotate = 0.0;
    double m_opacityValue = 1.0;
    double m_blurScale = 1.0;
    bool m_pinchEnabled = true;
    double m_pinchStrength = 1.0;
    double m_meshWarpTimeScale = 1.0;
    int m_presetIndex = 0;
    std::array<double, 4> m_audioEnergy = {0.0, 0.0, 0.0, 0.0};

    QTimer m_frameTimer;
    QMetaObject::Connection m_winVisConn;
    QMetaObject::Connection m_winVisibleConn;
    QMetaObject::Connection m_offscreenFrameConn;
    int m_settleFrames = 0;
};

class RoundedArtworkItem : public QQuickItem {
    Q_OBJECT

    Q_PROPERTY(QUrl source READ source WRITE setSource NOTIFY sourceChanged)
    Q_PROPERTY(qreal radius READ radius WRITE setRadius NOTIFY radiusChanged)
    Q_PROPERTY(qreal verticalAlign READ verticalAlign WRITE setVerticalAlign NOTIFY verticalAlignChanged)
    Q_PROPERTY(QSize sourceSize READ sourceSize WRITE setSourceSize NOTIFY sourceSizeChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY readyChanged)
    Q_PROPERTY(bool artistPictures READ artistPictures WRITE setArtistPictures NOTIFY artistPicturesChanged)
    Q_PROPERTY(bool webpSupported READ webpSupported CONSTANT)

public:
    explicit RoundedArtworkItem(QQuickItem *parent = nullptr);
    ~RoundedArtworkItem() override;

    QUrl source() const { return m_source; }
    void setSource(const QUrl &url);

    qreal radius() const { return m_radius; }
    void setRadius(qreal r);

    qreal verticalAlign() const { return m_verticalAlign; }
    void setVerticalAlign(qreal align);

    QSize sourceSize() const { return m_sourceSize; }
    void setSourceSize(const QSize &sz);

    bool artistPictures() const { return m_artistPictures; }
    void setArtistPictures(bool artistPictures);

    bool ready() const { return m_ready; }
    bool webpSupported() const;

    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *data) override;

signals:
    void sourceChanged();
    void radiusChanged();
    void verticalAlignChanged();
    void sourceSizeChanged();
    void artistPicturesChanged();
    void readyChanged();

private:
    void startLoad();
    void fetchNetwork(const QUrl &fetchUrl, bool isFallback, quint64 gen);
    void decodeAsync(const QByteArray &bytes, const QUrl &fetchUrl, bool isFallback, quint64 gen);
    void setReady(bool r);

    QUrl m_source;
    qreal m_radius = 0.0;
    qreal m_verticalAlign = 0.5;
    QSize m_sourceSize;
    bool m_artistPictures = false;
    bool m_ready = false;
    bool m_textureDirty = false;
    quint64 m_loadGen = 0;
    QImage m_image;
    QSize m_imageSize;
    QPointer<QNetworkReply> m_reply;
    qreal m_lastGeomW = -1.0;
    qreal m_lastGeomH = -1.0;
    qreal m_lastGeomRadius = -1.0;
    qreal m_lastGeomVertAlign = -1.0;
    QSize m_lastGeomImgSize;
    QRectF m_lastGeomSubRect;
};

class DualKawaseRhiBackdrop : public QQuickItem {
    Q_OBJECT

    Q_PROPERTY(QQuickItem *textureSource READ textureSource WRITE setTextureSource NOTIFY textureSourceChanged)
    Q_PROPERTY(double blurStrength READ blurStrength WRITE setBlurStrength NOTIFY paramsChanged)
    Q_PROPERTY(double saturation READ saturation WRITE setSaturation NOTIFY paramsChanged)
    Q_PROPERTY(int iterations READ iterations WRITE setIterations NOTIFY paramsChanged)
    Q_PROPERTY(double cornerRadius READ cornerRadius WRITE setCornerRadius NOTIFY paramsChanged)
    Q_PROPERTY(QRectF sourceRect READ sourceRect WRITE setSourceRect NOTIFY paramsChanged)

public:
    explicit DualKawaseRhiBackdrop(QQuickItem *parent = nullptr);
    ~DualKawaseRhiBackdrop() override;

    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *data) override;

    QQuickItem *textureSource() const { return m_textureSource; }
    void setTextureSource(QQuickItem *src);

    double blurStrength() const { return m_blurStrength; }
    void setBlurStrength(double v);

    double saturation() const { return m_saturation; }
    void setSaturation(double v);

    int iterations() const { return m_iterations; }
    void setIterations(int v);

    double cornerRadius() const { return m_cornerRadius; }
    void setCornerRadius(double v);

    QRectF sourceRect() const { return m_sourceRect; }
    void setSourceRect(const QRectF &r);

signals:
    void textureSourceChanged();
    void paramsChanged();

protected:
    void itemChange(ItemChange change, const ItemChangeData &value) override;

private:
    QPointer<QQuickItem> m_textureSource;
    QMetaObject::Connection m_syncConn;
    std::shared_ptr<std::atomic<bool>> m_armed = std::make_shared<std::atomic<bool>>(true);
    double m_blurStrength = 0.90;
    double m_saturation = 1.85;
    int m_iterations = 4;
    double m_cornerRadius = 0.0;
    QRectF m_sourceRect;
};

extern "C" void youly_register_rhi_qml_types();
