#include "youly_rhi_bkg.h"
#include "cast_tv_encoder.h"
#include <QQmlAbstractUrlInterceptor>
#include <QQmlApplicationEngine>
#include <QQmlComponent>
#include <QQmlEngine>
#include <QQmlNetworkAccessManagerFactory>

#include <QBuffer>
#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDateTime>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QHash>
#include <QIcon>
#include <QSet>
#include <QImageReader>
#include <QNetworkDiskCache>
#include <QNetworkRequest>
#include <QQuickWindow>
#include <QRandomGenerator>
#include <QSGGeometry>
#include <QSGGeometryNode>
#include <QSGRenderNode>
#include <QSGTexture>
#include <QSGTextureMaterial>
#include <QSGTextureProvider>
#include <QStandardPaths>
#include <QThread>
#include <QThreadPool>
#include <rhi/qrhi.h>
#include <rhi/qshader.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <functional>
#include <list>
#include <memory>
#include <mutex>
#include <vector>

extern "C" {
struct YouLyPinchMeshFFI {
    float *vertices;
    size_t vertex_floats;
    uint16_t *indices;
    size_t index_count;
};
YouLyPinchMeshFFI youly_make_pinch_mesh(bool landscape, double strength, int32_t preset_idx);
void youly_free_pinch_mesh(YouLyPinchMeshFFI mesh);

struct YouLyMeshState;
struct YouLyFrameInput {
    uint32_t canvas_w;
    uint32_t canvas_h;
    double css_w;
    double dt_sec;
    bool lightweight;
    bool reduced_motion;
    bool pinch_enabled;
    bool playing;
    double audio_energy[4];
    double black_scrim;
    double white_scrim;
    double brightness;
    double contrast;
    double saturate;
    double hue_rotate;
    double opacity;
    double blur_scale;
    double pinch_strength;
    double mesh_warp_time_scale;
};
struct YouLyFrameOutput {
    float models[48];
    float mix;
    float black_scrim;
    float instance_step;
    float contrast;
    float saturation;
    float blur_sigma;
    int32_t blur_radius;
    float pinch_mix;
    float warp_mix;
    float white_scrim;
    float brightness;
    float grade;
    float dither_step;
    float hue_rotate;
    float opacity;
};
YouLyMeshState *youly_mesh_state_new();
void youly_mesh_state_free(YouLyMeshState *state);
void youly_mesh_state_begin_transition(YouLyMeshState *state);
void youly_mesh_step(YouLyMeshState *state, const YouLyFrameInput *input, YouLyFrameOutput *out);
void youly_audio_energy(double *out4);
}

namespace {

constexpr double kMeshRenderScale = 0.35;
constexpr double kMeshRenderScaleLightweight = 0.2;
constexpr int kMeshBlurDownsample = 4;

constexpr int kArtworkSize = 128;

QImage defaultArtworkImage() {
    QImage img(kArtworkSize, kArtworkSize, QImage::Format_RGBA8888);
    img.fill(QColor(30, 30, 40, 255));
    return img;
}

QImage prefilterArtwork(const QImage &src) {
    if (src.isNull()) {
        return defaultArtworkImage();
    }
    QImage cur = src;
    while (cur.width() > kArtworkSize * 2 || cur.height() > kArtworkSize * 2) {
        const int nw = std::max(kArtworkSize, (cur.width() + 1) >> 1);
        const int nh = std::max(kArtworkSize, (cur.height() + 1) >> 1);
        cur = cur.scaled(nw, nh, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    }
    if (cur.width() != kArtworkSize || cur.height() != kArtworkSize) {
        cur = cur.scaled(kArtworkSize, kArtworkSize, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    }
    return cur.format() == QImage::Format_RGBA8888 ? cur : cur.convertToFormat(QImage::Format_RGBA8888);
}

struct RotateUniformBlock {
    float uModels[3][16];
    float uBlackScrim;
    float uInstanceStep;
    float uMix;
    float uContrast;
    float uSaturation;
    float uFlipY;
    float _pad0[2];
};

struct BlurUniformBlock {
    float uTexel[2];
    float uDir[2];
    float uSigma;
    int32_t uRadius;
    float uFlipY;
    float uFlipUvY;
};

struct PinchUniformBlock {
    float uPinchMix;
    float uWarpMix;
    float uWhiteScrim;
    float uBrightness;
    float uGrade;
    float uDitherStep;
    float uHueRotate;
    float uOpacity;
    float uFlipY;
    float uFlipUvY;
    float _pad0[2];
};

QShader loadQsbShader(const QString &qrcPath) {
    QFile f(qrcPath);
    if (!f.open(QIODevice::ReadOnly)) {
        qWarning("YouLyRhiBkg: failed to open shader %s", qPrintable(qrcPath));
        return QShader();
    }
    return QShader::fromSerialized(f.readAll());
}

void buildPinchMeshFromRust(bool landscape, double strength, int presetIdx,
                            std::vector<float> &vertices, std::vector<uint16_t> &indices) {
    YouLyPinchMeshFFI mesh = youly_make_pinch_mesh(landscape, strength, presetIdx);
    if (mesh.vertices && mesh.vertex_floats > 0) {
        vertices.assign(mesh.vertices, mesh.vertices + mesh.vertex_floats);
    } else {
        vertices.clear();
    }
    if (mesh.indices && mesh.index_count > 0) {
        indices.assign(mesh.indices, mesh.indices + mesh.index_count);
    } else {
        indices.clear();
    }
    youly_free_pinch_mesh(mesh);
}

class YouLyRhiBkgRenderer : public QQuickRhiItemRenderer {
public:
    ~YouLyRhiBkgRenderer() override {
        releaseResources();
        youly_mesh_state_free(m_mesh);
    }

    void initialize(QRhiCommandBuffer *cb) override {
        Q_UNUSED(cb);
        QRhi *r = rhi();
        if (!r) return;

        if (r == m_lastRhi && m_rotateUbo && m_artworkTex && m_prevArtworkTex) {
            if (renderTarget() && !renderTarget()->pixelSize().isEmpty()) {
                ensureTargetsAndPipelines(r, renderTarget()->pixelSize());
            }
            if (!m_elapsed.isValid()) {
                m_elapsed.start();
            }
            return;
        }
        releaseResources();
        m_lastRhi = r;

        m_sampler.reset(r->newSampler(
            QRhiSampler::Linear, QRhiSampler::Linear, QRhiSampler::None,
            QRhiSampler::ClampToEdge, QRhiSampler::ClampToEdge));
        if (!m_sampler->create()) {
            releaseResources();
            return;
        }

        m_artSampler.reset(r->newSampler(
            QRhiSampler::Linear, QRhiSampler::Linear, QRhiSampler::Linear,
            QRhiSampler::ClampToEdge, QRhiSampler::ClampToEdge));
        if (!m_artSampler->create()) {
            releaseResources();
            return;
        }

        m_rotateUbo.reset(r->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(RotateUniformBlock)));
        if (!m_rotateUbo->create()) {
            releaseResources();
            return;
        }

        m_blurUboH.reset(r->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(BlurUniformBlock)));
        if (!m_blurUboH->create()) {
            releaseResources();
            return;
        }

        m_blurUboV.reset(r->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(BlurUniformBlock)));
        if (!m_blurUboV->create()) {
            releaseResources();
            return;
        }

        m_pinchUbo.reset(r->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(PinchUniformBlock)));
        if (!m_pinchUbo->create()) {
            releaseResources();
            return;
        }

        m_uploadedGen = 0;
        m_artworkDirty = false;
        ensurePlaceholderTextures(r);
        if (renderTarget() && !renderTarget()->pixelSize().isEmpty()) {
            ensureTargetsAndPipelines(r, renderTarget()->pixelSize());
        }
        if (!m_elapsed.isValid()) {
            m_elapsed.start();
        }
    }

    void synchronize(QQuickRhiItem *item) override {
        auto *bkg = static_cast<YouLyRhiBkg *>(item);
        m_playing = bkg->playing();
        m_lightweight = bkg->lightweight();
        m_reducedMotion = bkg->reducedMotion();
        m_blackScrim = bkg->blackScrim();
        m_whiteScrim = bkg->whiteScrim();
        m_brightness = bkg->brightness();
        m_contrast = bkg->contrast();
        m_saturate = bkg->saturate();
        m_hueRotate = bkg->hueRotate();
        m_opacity = bkg->opacityValue();
        m_blurScale = bkg->blurScale();
        m_pinchEnabled = bkg->pinchEnabled();
        m_pinchStrength = bkg->pinchStrength();
        m_warpTimeScale = bkg->meshWarpTimeScale();
        const int requestedPreset = bkg->presetIndex();
        m_audioEnergy = bkg->audioEnergy();
        m_cssWidth = std::max(1.0, bkg->width());
        m_externalEnergy = bkg->externalAudioEnergy();

        if (bkg->artworkGeneration() != m_uploadedGen) {
            m_pendingArtwork = bkg->artworkImage();
            m_pendingPrevious = bkg->previousArtworkImage();
            m_uploadedGen = bkg->artworkGeneration();
            m_artworkDirty = true;
        }
        static const int kSessionPreset = QRandomGenerator::global()->bounded(5);
        m_presetIndex = requestedPreset >= 0 ? (requestedPreset % 5) : kSessionPreset;
    }

    void render(QRhiCommandBuffer *cb) override {
        QRhi *r = rhi();
        if (!r || !cb || !renderTarget()) return;

        const QSize outSize = renderTarget()->pixelSize();
        if (outSize.isEmpty()) return;

        if (outSize != m_lastOutSize || m_lightweight != m_lastLightweight ||
            renderTarget()->renderPassDescriptor() != m_lastOutRp ||
            !m_rotatePipe || !m_blurPipe || !m_pinchPipe) {
            ensureTargetsAndPipelines(r, outSize);
        }

        const bool landscape = m_scaledCanvasSize.width() > m_scaledCanvasSize.height();
        const double strength = std::clamp(m_pinchStrength, 0.0, 1.0);

        if (m_meshActiveLandscape != landscape ||
            std::abs(m_meshActiveStrength - strength) > 1e-4 ||
            m_meshActivePreset != m_presetIndex) {
            rebuildPinchMeshBuffers(r, landscape, strength, m_presetIndex);
        }

        QRhiResourceUpdateBatch *u = r->nextResourceUpdateBatch();
        bool srbNeedsRebuild = false;
        if (m_artworkDirty && !m_pendingArtwork.isNull()) {
            srbNeedsRebuild |= uploadImage(r, u, m_artworkTex, m_pendingArtwork);
            if (!m_pendingPrevious.isNull()) {
                srbNeedsRebuild |= uploadImage(r, u, m_prevArtworkTex, m_pendingPrevious);
            } else {
                srbNeedsRebuild |= uploadImage(r, u, m_prevArtworkTex, defaultArtworkImage());
            }
            youly_mesh_state_begin_transition(m_mesh);
            m_artworkDirty = false;
            m_placeholderDirty = false;
        } else if (m_placeholderDirty) {
            const QImage blank = defaultArtworkImage();
            if (m_artworkTex) {
                u->uploadTexture(m_artworkTex.get(), blank);
                u->generateMips(m_artworkTex.get());
            }
            if (m_prevArtworkTex) {
                u->uploadTexture(m_prevArtworkTex.get(), blank);
                u->generateMips(m_prevArtworkTex.get());
            }
            m_placeholderDirty = false;
        }
        if (m_meshDirty && m_meshVbo && m_meshIbo && !m_pendingVerts.empty() && !m_pendingIdxs.empty()) {
            u->uploadStaticBuffer(m_meshVbo.get(), m_pendingVerts.data());
            u->uploadStaticBuffer(m_meshIbo.get(), m_pendingIdxs.data());
            m_meshDirty = false;
        }
        if (srbNeedsRebuild) {
            rebuildRotateSrb();
        }
        if (!m_renderRt || !m_blurRt || !m_rotatePipe || !m_blurPipe || !m_pinchPipe
            || !m_rotateSrb || !m_blurSrbH || !m_blurSrbV || !m_pinchSrb
            || !m_rotateUbo || !m_blurUboH || !m_blurUboV || !m_pinchUbo
            || !m_meshVbo || !m_meshIbo || m_meshIndexCount == 0) {
            u->release();
            return;
        }

        YouLyFrameInput in = {};
        in.canvas_w = static_cast<uint32_t>(std::max(1, m_scaledCanvasSize.width()));
        in.canvas_h = static_cast<uint32_t>(std::max(1, m_scaledCanvasSize.height()));
        in.css_w = m_cssWidth;
        in.dt_sec = static_cast<double>(m_elapsed.nsecsElapsed()) / 1.0e9;
        m_elapsed.restart();
        in.lightweight = m_lightweight;
        in.reduced_motion = m_reducedMotion;
        in.pinch_enabled = m_pinchEnabled;
        in.playing = m_playing;
        if (m_externalEnergy) {
            for (int i = 0; i < 4; ++i) in.audio_energy[i] = m_audioEnergy[i];
        } else {
            youly_audio_energy(in.audio_energy);
        }
        in.black_scrim = m_blackScrim;
        in.white_scrim = m_whiteScrim;
        in.brightness = m_brightness;
        in.contrast = m_contrast;
        in.saturate = m_saturate;
        in.hue_rotate = m_hueRotate;
        in.opacity = m_opacity;
        in.blur_scale = m_blurScale;
        in.pinch_strength = m_pinchStrength;
        in.mesh_warp_time_scale = m_warpTimeScale;
        YouLyFrameOutput frame = {};
        youly_mesh_step(m_mesh, &in, &frame);

        const float flipY = r->isYUpInNDC() ? 1.0f : -1.0f;
        const float flipUvY = r->isYUpInFramebuffer() ? 0.0f : 1.0f;

        RotateUniformBlock rotUbo = {};
        static_assert(sizeof(rotUbo.uModels) == sizeof(frame.models), "model matrices must line up");
        std::memcpy(rotUbo.uModels, frame.models, sizeof(rotUbo.uModels));
        rotUbo.uBlackScrim = frame.black_scrim;
        rotUbo.uInstanceStep = frame.instance_step;
        rotUbo.uMix = frame.mix;
        rotUbo.uContrast = frame.contrast;
        rotUbo.uSaturation = frame.saturation;
        rotUbo.uFlipY = flipY;
        u->updateDynamicBuffer(m_rotateUbo.get(), 0, sizeof(rotUbo), &rotUbo);

        const bool blurOn = frame.blur_radius > 0;
        const float sigma = frame.blur_sigma;
        const int radius = frame.blur_radius;

        BlurUniformBlock blurH = {};
        blurH.uTexel[0] = 1.0f / std::max(1, m_blurSize.width());
        blurH.uTexel[1] = 1.0f / std::max(1, m_blurSize.height());
        blurH.uDir[0] = 1.0f; blurH.uDir[1] = 0.0f;
        blurH.uSigma = std::max(0.5f, sigma);
        blurH.uRadius = radius;
        blurH.uFlipY = flipY;
        blurH.uFlipUvY = flipUvY;
        u->updateDynamicBuffer(m_blurUboH.get(), 0, sizeof(blurH), &blurH);

        BlurUniformBlock blurV = blurH;
        blurV.uDir[0] = 0.0f; blurV.uDir[1] = 1.0f;
        u->updateDynamicBuffer(m_blurUboV.get(), 0, sizeof(blurV), &blurV);

        PinchUniformBlock pinchUbo = {};
        pinchUbo.uPinchMix = frame.pinch_mix;
        pinchUbo.uWarpMix = frame.warp_mix;
        pinchUbo.uWhiteScrim = frame.white_scrim;
        pinchUbo.uBrightness = frame.brightness;
        pinchUbo.uGrade = frame.grade;
        pinchUbo.uDitherStep = frame.dither_step;
        pinchUbo.uHueRotate = frame.hue_rotate;
        pinchUbo.uOpacity = frame.opacity;
        pinchUbo.uFlipY = flipY;
        pinchUbo.uFlipUvY = flipUvY;
        u->updateDynamicBuffer(m_pinchUbo.get(), 0, sizeof(pinchUbo), &pinchUbo);

        cb->beginPass(m_renderRt.get(), Qt::black, {1.0f, 0}, u);
        cb->setGraphicsPipeline(m_rotatePipe.get());
        cb->setViewport(QRhiViewport(0, 0, m_blurSize.width(), m_blurSize.height()));
        cb->setShaderResources(m_rotateSrb.get());
        cb->draw(6, 3);
        cb->endPass();

        if (blurOn) {
            cb->beginPass(m_blurRt.get(), Qt::black, {1.0f, 0});
            cb->setGraphicsPipeline(m_blurPipe.get());
            cb->setViewport(QRhiViewport(0, 0, m_blurSize.width(), m_blurSize.height()));
            cb->setShaderResources(m_blurSrbH.get());
            cb->draw(3);
            cb->endPass();

            cb->beginPass(m_renderRt.get(), Qt::black, {1.0f, 0});
            cb->setGraphicsPipeline(m_blurPipe.get());
            cb->setViewport(QRhiViewport(0, 0, m_blurSize.width(), m_blurSize.height()));
            cb->setShaderResources(m_blurSrbV.get());
            cb->draw(3);
            cb->endPass();
        }

        cb->beginPass(renderTarget(), Qt::black, {1.0f, 0});
        cb->setGraphicsPipeline(m_pinchPipe.get());
        cb->setViewport(QRhiViewport(0, 0, outSize.width(), outSize.height()));
        cb->setShaderResources(m_pinchSrb.get());
        const QRhiCommandBuffer::VertexInput vbufBinding(m_meshVbo.get(), 0);
        cb->setVertexInput(0, 1, &vbufBinding, m_meshIbo.get(), 0, QRhiCommandBuffer::IndexUInt16);
        cb->drawIndexed(m_meshIndexCount);
        cb->endPass();
    }

private:
    static constexpr int kArtworkTexSize = kArtworkSize;

    QRhiTexture *newArtworkTexture(QRhi *r) {
        return r->newTexture(QRhiTexture::RGBA8, QSize(kArtworkTexSize, kArtworkTexSize), 1,
                             QRhiTexture::MipMapped | QRhiTexture::UsedWithGenerateMips);
    }

    void ensurePlaceholderTextures(QRhi *r) {
        m_artworkTex.reset(newArtworkTexture(r));
        m_artworkTex->create();
        m_prevArtworkTex.reset(newArtworkTexture(r));
        m_prevArtworkTex->create();
        m_placeholderDirty = true;
    }

    bool uploadImage(QRhi *r, QRhiResourceUpdateBatch *u, std::unique_ptr<QRhiTexture> &tex, const QImage &src) {
        const QImage rgba = prefilterArtwork(src);
        bool recreated = false;
        if (!tex) {
            tex.reset(newArtworkTexture(r));
            tex->create();
            recreated = true;
        }
        u->uploadTexture(tex.get(), rgba);
        u->generateMips(tex.get());
        return recreated;
    }

    void rebuildRotateSrb() {
        if (!m_rotateSrb || !m_rotateUbo || !m_artworkTex || !m_prevArtworkTex || !m_artSampler) {
            m_rotateSrb.reset();
            return;
        }
        m_rotateSrb->destroy();
        m_rotateSrb->setBindings({
            QRhiShaderResourceBinding::uniformBuffer(0, QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage, m_rotateUbo.get()),
            QRhiShaderResourceBinding::sampledTexture(1, QRhiShaderResourceBinding::FragmentStage, m_artworkTex.get(), m_artSampler.get()),
            QRhiShaderResourceBinding::sampledTexture(2, QRhiShaderResourceBinding::FragmentStage, m_prevArtworkTex.get(), m_artSampler.get()),
        });
        if (!m_rotateSrb->create()) {
            m_rotateSrb.reset();
        }
    }

    void rebuildPinchMeshBuffers(QRhi *r, bool landscape, double strength, int presetIdx) {
        buildPinchMeshFromRust(landscape, strength, presetIdx, m_pendingVerts, m_pendingIdxs);
        m_meshActiveLandscape = landscape;
        m_meshActiveStrength = strength;
        m_meshActivePreset = presetIdx;
        m_meshDirty = true;

        if (m_pendingVerts.empty() || m_pendingIdxs.empty()) {
            m_meshVbo.reset();
            m_meshIbo.reset();
            m_meshIndexCount = 0;
            return;
        }
        m_meshVbo.reset(r->newBuffer(QRhiBuffer::Immutable, QRhiBuffer::VertexBuffer, m_pendingVerts.size() * sizeof(float)));
        m_meshIbo.reset(r->newBuffer(QRhiBuffer::Immutable, QRhiBuffer::IndexBuffer, m_pendingIdxs.size() * sizeof(uint16_t)));
        if (!m_meshVbo->create() || !m_meshIbo->create()) {
            m_meshVbo.reset();
            m_meshIbo.reset();
            m_meshIndexCount = 0;
            return;
        }
        m_meshIndexCount = static_cast<quint32>(m_pendingIdxs.size());
    }

    void releaseResources() {
        m_rotatePipe.reset();
        m_blurPipe.reset();
        m_pinchPipe.reset();
        m_lastOutRp = nullptr;
        m_rotateSrb.reset();
        m_blurSrbH.reset();
        m_blurSrbV.reset();
        m_pinchSrb.reset();
        m_renderRt.reset();
        m_blurRt.reset();
        m_renderRp.reset();
        m_blurRp.reset();
        m_renderTex.reset();
        m_blurTex.reset();
        m_artworkTex.reset();
        m_prevArtworkTex.reset();
        m_meshVbo.reset();
        m_meshIbo.reset();
        m_rotateUbo.reset();
        m_blurUboH.reset();
        m_blurUboV.reset();
        m_pinchUbo.reset();
        m_sampler.reset();
        m_artSampler.reset();
        m_lastOutSize = QSize();
    }

    void ensureTargetsAndPipelines(QRhi *r, const QSize &outSize) {
        if (outSize.isEmpty()) return;
        m_lastOutSize = outSize;
        m_lastLightweight = m_lightweight;
        m_lastOutRp = renderTarget() ? renderTarget()->renderPassDescriptor() : nullptr;

        // Release dependent GPU resources in reverse dependency order before recreating textures/RTs
        m_rotatePipe.reset();
        m_blurPipe.reset();
        m_pinchPipe.reset();
        m_rotateSrb.reset();
        m_blurSrbH.reset();
        m_blurSrbV.reset();
        m_pinchSrb.reset();
        m_renderRt.reset();
        m_blurRt.reset();
        m_renderRp.reset();
        m_blurRp.reset();
        m_renderTex.reset();
        m_blurTex.reset();

        const double renderScale = m_lightweight ? kMeshRenderScaleLightweight : kMeshRenderScale;
        const int cw = std::max(1, static_cast<int>(std::llround(outSize.width() * renderScale)));
        const int ch = std::max(1, static_cast<int>(std::llround(outSize.height() * renderScale)));
        m_scaledCanvasSize = QSize(cw, ch);

        const int bw = std::max(1, cw / kMeshBlurDownsample);
        const int bh = std::max(1, ch / kMeshBlurDownsample);
        m_blurSize = QSize(bw, bh);

        const QRhiTexture::Format fmt = r->isTextureFormatSupported(QRhiTexture::RGBA16F)
            ? QRhiTexture::RGBA16F
            : QRhiTexture::RGBA8;

        if (!m_sampler || !m_artSampler || !m_rotateUbo || !m_blurUboH || !m_blurUboV || !m_pinchUbo || !m_lastOutRp) {
            return;
        }

        m_renderTex.reset(r->newTexture(fmt, m_blurSize, 1, QRhiTexture::RenderTarget));
        if (!m_renderTex->create()) {
            m_renderTex.reset();
            return;
        }
        m_renderRt.reset(r->newTextureRenderTarget({m_renderTex.get()}));
        m_renderRp.reset(m_renderRt->newCompatibleRenderPassDescriptor());
        if (!m_renderRp) {
            m_renderRt.reset();
            m_renderTex.reset();
            return;
        }
        m_renderRt->setRenderPassDescriptor(m_renderRp.get());
        if (!m_renderRt->create()) {
            m_renderRt.reset();
            m_renderRp.reset();
            m_renderTex.reset();
            return;
        }

        m_blurTex.reset(r->newTexture(fmt, m_blurSize, 1, QRhiTexture::RenderTarget));
        if (!m_blurTex->create()) {
            m_blurTex.reset();
            return;
        }
        m_blurRt.reset(r->newTextureRenderTarget({m_blurTex.get()}));
        m_blurRp.reset(m_blurRt->newCompatibleRenderPassDescriptor());
        if (!m_blurRp) {
            m_blurRt.reset();
            m_blurTex.reset();
            return;
        }
        m_blurRt->setRenderPassDescriptor(m_blurRp.get());
        if (!m_blurRt->create()) {
            m_blurRt.reset();
            m_blurRp.reset();
            m_blurTex.reset();
            return;
        }

        const bool landscape = outSize.width() > outSize.height();
        const double strength = std::clamp(m_pinchStrength, 0.0, 1.0);
        rebuildPinchMeshBuffers(r, landscape, strength, m_presetIndex);

        m_rotateSrb.reset(r->newShaderResourceBindings());
        rebuildRotateSrb();
        if (!m_rotateSrb) {
            return;
        }

        m_blurSrbH.reset(r->newShaderResourceBindings());
        m_blurSrbH->setBindings({
            QRhiShaderResourceBinding::uniformBuffer(0, QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage, m_blurUboH.get()),
            QRhiShaderResourceBinding::sampledTexture(1, QRhiShaderResourceBinding::FragmentStage, m_renderTex.get(), m_sampler.get()),
        });
        if (!m_blurSrbH->create()) {
            m_blurSrbH.reset();
            return;
        }

        m_blurSrbV.reset(r->newShaderResourceBindings());
        m_blurSrbV->setBindings({
            QRhiShaderResourceBinding::uniformBuffer(0, QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage, m_blurUboV.get()),
            QRhiShaderResourceBinding::sampledTexture(1, QRhiShaderResourceBinding::FragmentStage, m_blurTex.get(), m_sampler.get()),
        });
        if (!m_blurSrbV->create()) {
            m_blurSrbV.reset();
            return;
        }

        m_pinchSrb.reset(r->newShaderResourceBindings());
        m_pinchSrb->setBindings({
            QRhiShaderResourceBinding::uniformBuffer(0, QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage, m_pinchUbo.get()),
            QRhiShaderResourceBinding::sampledTexture(1, QRhiShaderResourceBinding::FragmentStage, m_renderTex.get(), m_sampler.get()),
        });
        if (!m_pinchSrb->create()) {
            m_pinchSrb.reset();
            return;
        }

        if (!m_rotateVertShader.isValid()) {
            m_rotateVertShader = loadQsbShader(QStringLiteral(":/shaders/mesh_rotate.vert.qsb"));
            m_rotateFragShader = loadQsbShader(QStringLiteral(":/shaders/mesh_rotate.frag.qsb"));
            m_blurVertShader = loadQsbShader(QStringLiteral(":/shaders/mesh_fullscreen.vert.qsb"));
            m_blurFragShader = loadQsbShader(QStringLiteral(":/shaders/mesh_blur.frag.qsb"));
            m_pinchVertShader = loadQsbShader(QStringLiteral(":/shaders/mesh_pinch.vert.qsb"));
            m_pinchFragShader = loadQsbShader(QStringLiteral(":/shaders/mesh_pinch.frag.qsb"));
        }
        if (!m_rotateVertShader.isValid() || !m_rotateFragShader.isValid()
            || !m_blurVertShader.isValid() || !m_blurFragShader.isValid()
            || !m_pinchVertShader.isValid() || !m_pinchFragShader.isValid()) {
            return;
        }

        m_rotatePipe.reset(r->newGraphicsPipeline());
        m_rotatePipe->setCullMode(QRhiGraphicsPipeline::None);
        m_rotatePipe->setShaderStages({
            {QRhiShaderStage::Vertex, m_rotateVertShader},
            {QRhiShaderStage::Fragment, m_rotateFragShader},
        });
        m_rotatePipe->setShaderResourceBindings(m_rotateSrb.get());
        m_rotatePipe->setRenderPassDescriptor(m_renderRp.get());
        if (!m_rotatePipe->create()) {
            qWarning("YouLyRhiBkg: m_rotatePipe->create() failed");
            m_rotatePipe.reset();
            return;
        }

        m_blurPipe.reset(r->newGraphicsPipeline());
        m_blurPipe->setShaderStages({
            {QRhiShaderStage::Vertex, m_blurVertShader},
            {QRhiShaderStage::Fragment, m_blurFragShader},
        });
        m_blurPipe->setShaderResourceBindings(m_blurSrbH.get());
        m_blurPipe->setRenderPassDescriptor(m_blurRp.get());
        if (!m_blurPipe->create()) {
            qWarning("YouLyRhiBkg: m_blurPipe->create() failed");
            m_blurPipe.reset();
            return;
        }

        QRhiVertexInputLayout pinchInput;
        pinchInput.setBindings({{6 * sizeof(float)}});
        pinchInput.setAttributes({
            {0, 0, QRhiVertexInputAttribute::Float2, 0},
            {0, 1, QRhiVertexInputAttribute::Float2, 2 * sizeof(float)},
            {0, 2, QRhiVertexInputAttribute::Float2, 4 * sizeof(float)},
        });

        m_pinchPipe.reset(r->newGraphicsPipeline());
        m_pinchPipe->setCullMode(QRhiGraphicsPipeline::None);
        m_pinchPipe->setShaderStages({
            {QRhiShaderStage::Vertex, m_pinchVertShader},
            {QRhiShaderStage::Fragment, m_pinchFragShader},
        });
        m_pinchPipe->setVertexInputLayout(pinchInput);
        m_pinchPipe->setShaderResourceBindings(m_pinchSrb.get());
        m_pinchPipe->setRenderPassDescriptor(m_lastOutRp);
        if (!m_pinchPipe->create()) {
            qWarning("YouLyRhiBkg: m_pinchPipe->create() failed");
            m_pinchPipe.reset();
        }
    }

    QSize m_lastOutSize;
    QSize m_scaledCanvasSize;
    QSize m_blurSize;
    bool m_lastLightweight = false;
    QElapsedTimer m_elapsed;

    std::unique_ptr<QRhiSampler> m_sampler, m_artSampler;
    std::unique_ptr<QRhiBuffer> m_rotateUbo, m_blurUboH, m_blurUboV, m_pinchUbo;
    std::unique_ptr<QRhiBuffer> m_meshVbo, m_meshIbo;
    quint32 m_meshIndexCount = 0;
    bool m_meshActiveLandscape = true;
    double m_meshActiveStrength = -1.0;
    int m_meshActivePreset = -1;

    std::unique_ptr<QRhiTexture> m_artworkTex, m_prevArtworkTex, m_renderTex, m_blurTex;
    std::unique_ptr<QRhiRenderPassDescriptor> m_renderRp, m_blurRp;
    std::unique_ptr<QRhiTextureRenderTarget> m_renderRt, m_blurRt;
    QRhiRenderPassDescriptor *m_lastOutRp = nullptr;
    QShader m_rotateVertShader, m_rotateFragShader;
    QShader m_blurVertShader, m_blurFragShader;
    QShader m_pinchVertShader, m_pinchFragShader;
    std::unique_ptr<QRhiShaderResourceBindings> m_rotateSrb, m_blurSrbH, m_blurSrbV, m_pinchSrb;
    std::unique_ptr<QRhiGraphicsPipeline> m_rotatePipe, m_blurPipe, m_pinchPipe;

    QImage m_pendingArtwork, m_pendingPrevious;
    QRhi *m_lastRhi = nullptr;
    quint64 m_uploadedGen = 0;
    bool m_artworkDirty = false;
    bool m_placeholderDirty = false;
    bool m_meshDirty = false;
    std::vector<float> m_pendingVerts;
    std::vector<uint16_t> m_pendingIdxs;

    bool m_playing = true;
    bool m_lightweight = false;
    bool m_reducedMotion = false;
    bool m_pinchEnabled = true;
    double m_blackScrim = 0.5, m_whiteScrim = 0.1, m_brightness = 1.0, m_contrast = 1.0;
    double m_saturate = 1.0, m_hueRotate = 0.0, m_opacity = 1.0, m_blurScale = 1.0;
    double m_pinchStrength = 1.0, m_warpTimeScale = 1.0, m_cssWidth = 1180.0;
    int m_presetIndex = 0;
    bool m_externalEnergy = false;
    std::array<double, 4> m_audioEnergy = {0, 0, 0, 0};

    YouLyMeshState *m_mesh = youly_mesh_state_new();
};

}

YouLyRhiBkg::YouLyRhiBkg(QQuickItem *parent) : QQuickRhiItem(parent) {
    m_presetIndex = QRandomGenerator::global()->bounded(5);
    m_frameTimer.setInterval(33);
    connect(&m_frameTimer, &QTimer::timeout, this, [this]() {
        QQuickWindow *win = window();
        const bool isOffscreen = win && win->property("_amuseicOffscreen").toBool();
        if (!isVisible() || !win || (!isOffscreen && (!win->isVisible() || win->visibility() == QWindow::Minimized))) {
            m_frameTimer.stop();
            return;
        }
        if (m_reducedMotion) {
            if (m_settleFrames > 0) {
                --m_settleFrames;
            } else {
                m_frameTimer.stop();
                return;
            }
        }
        update();
    });
    syncFrameTimer();
}

void YouLyRhiBkg::syncFrameTimer() {
    QQuickWindow *win = window();
    const bool isOffscreen = win && win->property("_amuseicOffscreen").toBool();
    if (isOffscreen) {
        m_frameTimer.stop();
        return;
    }
    const bool winActive = win && win->isVisible() && win->visibility() != QWindow::Minimized;
    const bool needFrames = isVisible() && winActive && (!m_reducedMotion || m_settleFrames > 0);
    if (needFrames) {
        if (!m_frameTimer.isActive()) {
            m_frameTimer.start();
        }
    } else {
        m_frameTimer.stop();
    }
}

void YouLyRhiBkg::itemChange(ItemChange change, const ItemChangeData &value) {
    QQuickRhiItem::itemChange(change, value);
    if (change == ItemSceneChange) {
        if (m_winVisConn) {
            QObject::disconnect(m_winVisConn);
        }
        if (m_winVisibleConn) {
            QObject::disconnect(m_winVisibleConn);
        }
        if (m_offscreenFrameConn) {
            QObject::disconnect(m_offscreenFrameConn);
        }
        if (QQuickWindow *win = value.window) {
            if (auto *host = qobject_cast<CastTvEncoder *>(win->property("_amuseicFrameHost").value<QObject *>())) {
                m_offscreenFrameConn = QObject::connect(host, &CastTvEncoder::beforeOffscreenFrame, this, [this]() {
                    if (!isVisible()) {
                        return;
                    }
                    if (m_reducedMotion) {
                        if (m_settleFrames > 0) {
                            --m_settleFrames;
                        } else {
                            return;
                        }
                    }
                    update();
                });
            } else {
                m_winVisConn = QObject::connect(win, &QWindow::visibilityChanged, this, [this](QWindow::Visibility) {
                    syncFrameTimer();
                });
                m_winVisibleConn = QObject::connect(win, &QWindow::visibleChanged, this, [this](bool) {
                    syncFrameTimer();
                });
            }
        }
        syncFrameTimer();
    } else if (change == ItemVisibleHasChanged) {
        syncFrameTimer();
        if (value.boolValue) {
            update();
        }
    }
}

YouLyRhiBkg::~YouLyRhiBkg() {
    if (m_offscreenFrameConn) {
        QObject::disconnect(m_offscreenFrameConn);
    }
    if (m_winVisConn) {
        QObject::disconnect(m_winVisConn);
    }
    if (m_winVisibleConn) {
        QObject::disconnect(m_winVisibleConn);
    }
    if (QPointer<QNetworkReply> r = m_activeReply) {
        m_activeReply.clear();
        r->disconnect(this);
        r->abort();
        if (r) r->deleteLater();
    }
}

QQuickRhiItemRenderer *YouLyRhiBkg::createRenderer() {
    return new YouLyRhiBkgRenderer();
}

void YouLyRhiBkg::decodeArtworkAsync(const QByteArray &bytes, quint64 gen) {
    QPointer<YouLyRhiBkg> self(this);
    QThreadPool::globalInstance()->start([self, bytes, gen]() {
        QImage img;
        if (!img.loadFromData(bytes)) {
            img = QImage();
        }
        const QImage sized = prefilterArtwork(img);
        if (QCoreApplication *app = QCoreApplication::instance()) {
            QMetaObject::invokeMethod(app, [self, sized, gen]() {
                if (!self || self->m_loadGen != gen) return;
                self->setArtworkImage(sized);
            }, Qt::QueuedConnection);
        }
    });
}

void YouLyRhiBkg::setArtworkUrl(const QUrl &url) {
    if (m_artworkUrl == url) {
        return;
    }
    m_artworkUrl = url;
    emit artworkUrlChanged();
    ++m_loadGen;
    const quint64 gen = m_loadGen;

    if (QPointer<QNetworkReply> r = m_activeReply) {
        m_activeReply.clear();
        r->disconnect(this);
        r->abort();
        if (r) r->deleteLater();
    }

    if (!url.isValid() || url.isEmpty()) {
        setArtworkImage(defaultArtworkImage());
        return;
    }

    if (url.isLocalFile() || url.scheme() == QLatin1String("qrc")) {
        const QString path = url.isLocalFile()
            ? url.toLocalFile()
            : QStringLiteral(":") + url.path();
        QPointer<YouLyRhiBkg> self(this);
        QThreadPool::globalInstance()->start([self, path, gen]() {
            const QImage sized = prefilterArtwork(QImage(path));
            if (QCoreApplication *app = QCoreApplication::instance()) {
                QMetaObject::invokeMethod(app, [self, sized, gen]() {
                    if (!self || self->m_loadGen != gen) return;
                    self->setArtworkImage(sized);
                }, Qt::QueuedConnection);
            }
        });
        return;
    }

    // Apple Music artwork URLs often end in .webp; request .jpg for guaranteed Qt QImage decoding
    QUrl fetchUrl = url;
    QString urlStr = url.toString();
    if (urlStr.endsWith(QLatin1String(".webp"), Qt::CaseInsensitive)) {
        urlStr.chop(5);
        urlStr.append(QLatin1String(".jpg"));
        fetchUrl = QUrl(urlStr);
    }

    QQmlEngine *eng = qmlEngine(this);
    QNetworkAccessManager *nam = (eng && eng->networkAccessManager()) ? eng->networkAccessManager() : &m_nam;

    QNetworkRequest req(fetchUrl);
    req.setHeader(QNetworkRequest::UserAgentHeader, QStringLiteral("Mozilla/5.0"));
    req.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::NoLessSafeRedirectPolicy);
    req.setAttribute(QNetworkRequest::CacheLoadControlAttribute, QNetworkRequest::PreferCache);
    QNetworkReply *reply = nam->get(req);
    m_activeReply = reply;
    QPointer<YouLyRhiBkg> self(this);
    QPointer<QNetworkReply> safeReply(reply);
    connect(reply, &QNetworkReply::finished, this, [self, safeReply, fetchUrl, gen]() {
        if (safeReply) safeReply->deleteLater();
        if (!self || !safeReply) return;
        if (self->m_activeReply == safeReply) {
            self->m_activeReply = nullptr;
        }
        if (self->m_loadGen == gen) {
            if (safeReply->error() == QNetworkReply::NoError) {
                const QByteArray bytes = safeReply->readAll();
                if (!bytes.isEmpty()) {
                    self->decodeArtworkAsync(bytes, gen);
                } else {
                    self->setArtworkImage(defaultArtworkImage());
                }
            } else {
                qWarning("YouLyRhiBkg: artwork fetch failed (%s): %s",
                         qPrintable(fetchUrl.toString()), qPrintable(safeReply->errorString()));
                self->setArtworkImage(defaultArtworkImage());
            }
        }
    });
}

void YouLyRhiBkg::setArtworkImage(const QImage &img) {
    m_previousArtworkImage = m_artworkImage;
    m_artworkImage = img;
    ++m_artworkGeneration;
    m_settleFrames = m_reducedMotion ? 1 : 45;
    syncFrameTimer();
    emit artworkImageChanged();
    update();
}

void YouLyRhiBkg::setPlaying(bool v) { if (m_playing != v) { m_playing = v; syncFrameTimer(); emit paramsChanged(); update(); } }
void YouLyRhiBkg::setLightweight(bool v) { if (m_lightweight != v) { m_lightweight = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setReducedMotion(bool v) { if (m_reducedMotion != v) { m_reducedMotion = v; if (m_reducedMotion) { m_settleFrames = 0; } syncFrameTimer(); emit paramsChanged(); update(); } }
void YouLyRhiBkg::setBlackScrim(double v) { if (m_blackScrim != v) { m_blackScrim = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setWhiteScrim(double v) { if (m_whiteScrim != v) { m_whiteScrim = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setBrightness(double v) { if (m_brightness != v) { m_brightness = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setContrast(double v) { if (m_contrast != v) { m_contrast = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setSaturate(double v) { if (m_saturate != v) { m_saturate = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setHueRotate(double v) { if (m_hueRotate != v) { m_hueRotate = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setOpacityValue(double v) { if (m_opacityValue != v) { m_opacityValue = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setBlurScale(double v) { if (m_blurScale != v) { m_blurScale = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setPinchEnabled(bool v) { if (m_pinchEnabled != v) { m_pinchEnabled = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setPinchStrength(double v) { if (m_pinchStrength != v) { m_pinchStrength = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setMeshWarpTimeScale(double v) { if (m_meshWarpTimeScale != v) { m_meshWarpTimeScale = v; emit paramsChanged(); update(); } }
void YouLyRhiBkg::setPresetIndex(int v) { if (m_presetIndex != v) { m_presetIndex = v; emit paramsChanged(); update(); } }

void YouLyRhiBkg::setAudioEnergy(double e0, double e1, double e2, double e3) {
    m_externalAudioEnergy = true;
    m_audioEnergy = {e0, e1, e2, e3};
}

namespace {

QThreadPool *artworkDecodePool() {
    static QThreadPool *pool = []() {
        auto *p = new QThreadPool();
        const int cores = QThread::idealThreadCount();
        p->setMaxThreadCount(std::clamp(cores > 0 ? cores / 2 : 2, 2, 4));
        p->setExpiryTimeout(30000);
        return p;
    }();
    return pool;
}

QString amuseicCacheRootDir() {
    QString base = QStandardPaths::writableLocation(QStandardPaths::CacheLocation);
    if (base.isEmpty()) {
        base = QDir::tempPath();
    }
    if (!base.endsWith(QLatin1String("amuseic"), Qt::CaseInsensitive)) {
        base = QDir(base).filePath(QStringLiteral("amuseic"));
    }
    return base;
}

QString artworkMemKey(const QUrl &url, const QSize &targetSize) {
    return url.toString()
        + QLatin1Char('|')
        + QString::number(targetSize.width())
        + QLatin1Char('x')
        + QString::number(targetSize.height());
}

class ArtworkImageMemoryCache {
public:
    static constexpr size_t kMaxBytes = 24ull * 1024ull * 1024ull;
    // Skip caching very large decoded artworks (e.g. hero/backdrop) so they don't evict small UI thumbnails.
    static constexpr size_t kMaxEntryBytes = 2ull * 1024ull * 1024ull;

    bool get(const QString &key, QImage &out) {
        std::lock_guard<std::mutex> lock(m_mutex);
        auto it = m_index.find(key);
        if (it == m_index.end()) {
            return false;
        }
        m_lru.splice(m_lru.begin(), m_lru, it.value());
        out = it.value()->second;
        return true;
    }

    void insert(const QString &key, const QImage &img) {
        if (img.isNull()) {
            return;
        }
        const size_t bytes = static_cast<size_t>(std::max<qsizetype>(1, img.sizeInBytes()));
        if (bytes > kMaxEntryBytes) {
            return;
        }
        std::lock_guard<std::mutex> lock(m_mutex);
        auto it = m_index.find(key);
        if (it != m_index.end()) {
            const size_t oldBytes = static_cast<size_t>(std::max<qsizetype>(1, it.value()->second.sizeInBytes()));
            m_totalBytes = (m_totalBytes > oldBytes) ? (m_totalBytes - oldBytes) : 0;
            m_lru.erase(it.value());
            m_index.erase(it);
        }
        while (m_totalBytes + bytes > kMaxBytes && !m_lru.empty()) {
            const auto &tail = m_lru.back();
            const size_t tailBytes = static_cast<size_t>(std::max<qsizetype>(1, tail.second.sizeInBytes()));
            m_totalBytes = (m_totalBytes > tailBytes) ? (m_totalBytes - tailBytes) : 0;
            m_index.remove(tail.first);
            m_lru.pop_back();
        }
        m_lru.emplace_front(key, img);
        m_index.insert(key, m_lru.begin());
        m_totalBytes += bytes;
    }

    void clear() {
        std::lock_guard<std::mutex> lock(m_mutex);
        m_lru.clear();
        m_index.clear();
        m_totalBytes = 0;
    }

private:
    std::mutex m_mutex;
    std::list<std::pair<QString, QImage>> m_lru;
    QHash<QString, std::list<std::pair<QString, QImage>>::iterator> m_index;
    size_t m_totalBytes = 0;
};

ArtworkImageMemoryCache &artworkMemoryCache() {
    static ArtworkImageMemoryCache cache;
    return cache;
}

class ArtworkEncodedMemoryCache {
public:
    static constexpr size_t kMaxBytes = 16ull * 1024ull * 1024ull;
    static constexpr size_t kMaxEntryBytes = 2ull * 1024ull * 1024ull;

    bool get(const QString &key, QByteArray &out) {
        if (key.isEmpty()) {
            return false;
        }
        std::lock_guard<std::mutex> lock(m_mutex);
        auto it = m_index.find(key);
        if (it == m_index.end()) {
            return false;
        }
        m_lru.splice(m_lru.begin(), m_lru, it.value());
        out = it.value()->second;
        return true;
    }

    void insert(const QString &key, const QByteArray &bytes) {
        if (key.isEmpty() || bytes.isEmpty()) {
            return;
        }
        const size_t sz = static_cast<size_t>(bytes.size());
        if (sz > kMaxEntryBytes) {
            return;
        }
        std::lock_guard<std::mutex> lock(m_mutex);
        auto it = m_index.find(key);
        if (it != m_index.end()) {
            const size_t oldSz = static_cast<size_t>(it.value()->second.size());
            m_totalBytes = (m_totalBytes > oldSz) ? (m_totalBytes - oldSz) : 0;
            m_lru.erase(it.value());
            m_index.erase(it);
        }
        while (m_totalBytes + sz > kMaxBytes && !m_lru.empty()) {
            const auto &tail = m_lru.back();
            const size_t tailSz = static_cast<size_t>(tail.second.size());
            m_totalBytes = (m_totalBytes > tailSz) ? (m_totalBytes - tailSz) : 0;
            m_index.remove(tail.first);
            m_lru.pop_back();
        }
        m_lru.emplace_front(key, bytes);
        m_index.insert(key, m_lru.begin());
        m_totalBytes += sz;
    }

    void clear() {
        std::lock_guard<std::mutex> lock(m_mutex);
        m_lru.clear();
        m_index.clear();
        m_totalBytes = 0;
    }

private:
    std::mutex m_mutex;
    std::list<std::pair<QString, QByteArray>> m_lru;
    QHash<QString, std::list<std::pair<QString, QByteArray>>::iterator> m_index;
    size_t m_totalBytes = 0;
};

ArtworkEncodedMemoryCache &artworkEncodedCache() {
    static ArtworkEncodedMemoryCache cache;
    return cache;
}

// Encoded artwork bytes on disk, keyed by URL. Reads refresh the file's mtime,
// so pruning (oldest mtime first) and the TTL drop the least recently shown
// images instead of ones that are on screen every visit. One instance per kind
// of picture (artist portraits vs cover art) so a large cover working set
// cannot evict the artist list.
class ArtworkDiskCache {
public:
    static constexpr qint64 kPruneHeadroomBytes = 32ll * 1024ll * 1024ll;
    static constexpr qint64 kMaxEntryBytes = 16ll * 1024ll * 1024ll;
    static constexpr qint64 kTtlSecs = 14ll * 24ll * 60ll * 60ll;

    ArtworkDiskCache(const QString &dirName, qint64 maxBytes)
        : m_dirPath(QDir(amuseicCacheRootDir()).filePath(dirName)),
          m_maxBytes(maxBytes) {
        QDir().mkpath(m_dirPath);
    }

    QByteArray read(const QString &urlStr) const {
        if (urlStr.isEmpty()) {
            return {};
        }
        const QString path = filePathForUrl(urlStr);
        QFileInfo fi(path);
        if (!fi.exists() || !fi.isFile()) {
            return {};
        }
        const qint64 ageSecs = fi.lastModified().secsTo(QDateTime::currentDateTime());
        if (ageSecs > kTtlSecs) {
            QFile::remove(path);
            return {};
        }
        QFile f(path);
        if (!f.open(QIODevice::ReadOnly)) {
            return {};
        }
        f.setFileTime(QDateTime::currentDateTime(), QFileDevice::FileModificationTime);
        return f.readAll();
    }

    void write(const QString &urlStr, const QByteArray &bytes) {
        if (urlStr.isEmpty() || bytes.isEmpty() || bytes.size() > kMaxEntryBytes) {
            return;
        }
        QDir().mkpath(m_dirPath);
        const QString finalPath = filePathForUrl(urlStr);
        const quint64 seq = m_tmpSeq.fetch_add(1, std::memory_order_relaxed);
        const QString tmpPath = finalPath
            + QStringLiteral(".tmp.")
            + QString::number(QCoreApplication::applicationPid())
            + QLatin1Char('.')
            + QString::number(seq);
        {
            QFile f(tmpPath);
            if (!f.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
                return;
            }
            if (f.write(bytes) != bytes.size()) {
                f.close();
                QFile::remove(tmpPath);
                return;
            }
            f.flush();
        }
        {
            std::lock_guard<std::mutex> lock(m_writeMutex);
            if (QFile::exists(finalPath)) {
                QFile::remove(finalPath);
            }
            if (!QFile::rename(tmpPath, finalPath)) {
                QFile::remove(tmpPath);
                return;
            }
        }
        const qint64 approx = m_approxBytes.fetch_add(bytes.size(), std::memory_order_relaxed) + bytes.size();
        if (approx > m_maxBytes + kPruneHeadroomBytes) {
            schedulePrune();
        }
    }

    void schedulePrune() {
        bool expected = false;
        if (!m_pruneRunning.compare_exchange_strong(expected, true, std::memory_order_acq_rel)) {
            return;
        }
        artworkDecodePool()->start([this]() {
            pruneSync();
            m_pruneRunning.store(false, std::memory_order_release);
        }, -2);
    }

    void pruneSync() {
        QDir dir(m_dirPath);
        if (!dir.exists()) {
            m_approxBytes.store(0, std::memory_order_relaxed);
            return;
        }
        const QDateTime now = QDateTime::currentDateTime();
        const QFileInfoList entries = dir.entryInfoList(QDir::Files | QDir::NoDotAndDotDot);
        struct DiskEntry {
            QString path;
            qint64 size;
            qint64 mtimeMs;
        };
        std::vector<DiskEntry> kept;
        kept.reserve(static_cast<size_t>(entries.size()));
        qint64 total = 0;
        for (const QFileInfo &fi : entries) {
            const QString name = fi.fileName();
            if (name.contains(QLatin1String(".tmp."))) {
                if (fi.lastModified().secsTo(now) > 60) {
                    QFile::remove(fi.absoluteFilePath());
                }
                continue;
            }
            if (fi.lastModified().secsTo(now) > kTtlSecs) {
                QFile::remove(fi.absoluteFilePath());
                continue;
            }
            total += fi.size();
            kept.push_back({fi.absoluteFilePath(), fi.size(), fi.lastModified().toMSecsSinceEpoch()});
        }
        if (total > m_maxBytes) {
            std::sort(kept.begin(), kept.end(), [](const DiskEntry &a, const DiskEntry &b) {
                return a.mtimeMs < b.mtimeMs;
            });
            for (const DiskEntry &e : kept) {
                if (total <= m_maxBytes) {
                    break;
                }
                if (QFile::remove(e.path)) {
                    total = std::max<qint64>(0, total - e.size);
                }
            }
        }
        m_approxBytes.store(total, std::memory_order_relaxed);
    }

    void clear() {
        QDir dir(m_dirPath);
        if (dir.exists()) {
            const QFileInfoList entries = dir.entryInfoList(QDir::Files | QDir::NoDotAndDotDot);
            for (const QFileInfo &fi : entries) {
                QFile::remove(fi.absoluteFilePath());
            }
        }
        m_approxBytes.store(0, std::memory_order_relaxed);
    }

private:
    QString filePathForUrl(const QString &urlStr) const {
        const QByteArray hex = QCryptographicHash::hash(urlStr.toUtf8(), QCryptographicHash::Sha256).toHex();
        return QDir(m_dirPath).filePath(QString::fromLatin1(hex) + QStringLiteral(".img"));
    }

    QString m_dirPath;
    qint64 m_maxBytes;
    std::mutex m_writeMutex;
    std::atomic<qint64> m_approxBytes{0};
    std::atomic<bool> m_pruneRunning{false};
    std::atomic<quint64> m_tmpSeq{0};
};

ArtworkDiskCache &artworkDiskCache(bool artistPictures) {
    static ArtworkDiskCache covers(QStringLiteral("artwork_images"), 1024ll * 1024ll * 1024ll);
    static ArtworkDiskCache artists(QStringLiteral("artwork_images_artists"), 128ll * 1024ll * 1024ll);
    return artistPictures ? artists : covers;
}

class ArtworkInFlightCoordinator {
public:
    using Callback = std::function<void(const QByteArray &, bool)>;

    void fetch(QNetworkAccessManager *nam, const QUrl &fetchUrl, bool artistPictures, Callback cb) {
        if (!nam || !fetchUrl.isValid()) {
            cb({}, false);
            return;
        }
        const QString urlKey = fetchUrl.toString();
        const QString waiterKey = (artistPictures ? QStringLiteral("artists\x1f")
                                                  : QStringLiteral("covers\x1f")) + urlKey;
        auto it = m_waiters.find(waiterKey);
        if (it != m_waiters.end()) {
            it.value().push_back(std::move(cb));
            return;
        }
        std::vector<Callback> list;
        list.push_back(std::move(cb));
        m_waiters.insert(waiterKey, std::move(list));

        QNetworkRequest req(fetchUrl);
        req.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::NoLessSafeRedirectPolicy);
        req.setAttribute(QNetworkRequest::Http2AllowedAttribute, true);
        req.setAttribute(QNetworkRequest::CacheLoadControlAttribute, QNetworkRequest::PreferCache);
        req.setAttribute(QNetworkRequest::CacheSaveControlAttribute, true);
        req.setHeader(QNetworkRequest::UserAgentHeader, QStringLiteral("Mozilla/5.0"));

        QNetworkReply *reply = nam->get(req);
        QPointer<QNetworkReply> safeReply(reply);
        QObject::connect(reply, &QNetworkReply::finished, nam, [this, safeReply, urlKey, waiterKey, artistPictures]() {
            QByteArray bytes;
            bool ok = false;
            if (safeReply) {
                if (safeReply->error() == QNetworkReply::NoError) {
                    bytes = safeReply->readAll();
                    ok = !bytes.isEmpty();
                }
                safeReply->deleteLater();
            }
            if (ok) {
                artworkEncodedCache().insert(urlKey, bytes);
                artworkDecodePool()->start([urlKey, bytes, artistPictures]() {
                    artworkDiskCache(artistPictures).write(urlKey, bytes);
                }, -2);
            }
            auto waiters = m_waiters.take(waiterKey);
            for (auto &fn : waiters) {
                fn(bytes, ok);
            }
        });
        QObject::connect(reply, &QObject::destroyed, [this, waiterKey]() {
            auto waiters = m_waiters.take(waiterKey);
            for (auto &fn : waiters) {
                fn({}, false);
            }
        });
    }

private:
    QHash<QString, std::vector<Callback>> m_waiters;
};

ArtworkInFlightCoordinator &artworkInFlight() {
    static ArtworkInFlightCoordinator coord;
    return coord;
}

struct RegisteredDiskCaches {
    std::mutex mutex;
    std::vector<QPointer<QNetworkDiskCache>> caches;
    std::atomic<quint64> workerSeq{0};

    void track(QNetworkDiskCache *c) {
        std::lock_guard<std::mutex> lock(mutex);
        caches.erase(std::remove_if(caches.begin(), caches.end(),
                                    [](const QPointer<QNetworkDiskCache> &p) { return p.isNull(); }),
                     caches.end());
        caches.emplace_back(c);
    }

    void clearAll() {
        std::vector<QPointer<QNetworkDiskCache>> snapshot;
        {
            std::lock_guard<std::mutex> lock(mutex);
            snapshot = caches;
        }
        for (const QPointer<QNetworkDiskCache> &p : snapshot) {
            if (QNetworkDiskCache *dc = p.data()) {
                QMetaObject::invokeMethod(dc, [p]() {
                    if (QNetworkDiskCache *c = p.data()) {
                        c->clear();
                    }
                }, Qt::QueuedConnection);
            }
        }
    }
};

RegisteredDiskCaches &registeredDiskCaches() {
    static RegisteredDiskCaches s;
    return s;
}

class AmuseicNetworkAccessManager : public QNetworkAccessManager {
public:
    explicit AmuseicNetworkAccessManager(QObject *parent = nullptr)
        : QNetworkAccessManager(parent) {}

protected:
    QNetworkReply *createRequest(Operation op, const QNetworkRequest &request, QIODevice *outgoingData = nullptr) override {
        if (op == GetOperation) {
            const QString scheme = request.url().scheme();
            if (scheme == QLatin1String("https") || scheme == QLatin1String("http")) {
                QNetworkRequest cachedReq(request);
                const QVariant loadCtrl = cachedReq.attribute(QNetworkRequest::CacheLoadControlAttribute);
                if (!loadCtrl.isValid() || loadCtrl.toInt() == QNetworkRequest::PreferNetwork) {
                    cachedReq.setAttribute(QNetworkRequest::CacheLoadControlAttribute, QNetworkRequest::PreferCache);
                }
                cachedReq.setAttribute(QNetworkRequest::CacheSaveControlAttribute, true);
                return QNetworkAccessManager::createRequest(op, cachedReq, outgoingData);
            }
        }
        return QNetworkAccessManager::createRequest(op, request, outgoingData);
    }
};

class AmuseicNetworkAccessManagerFactory : public QQmlNetworkAccessManagerFactory {
public:
    QNetworkAccessManager *create(QObject *parent) override {
        auto *nam = new AmuseicNetworkAccessManager(parent);
        auto *diskCache = new QNetworkDiskCache(nam);
        const bool isGuiThread = QCoreApplication::instance()
            && QThread::currentThread() == QCoreApplication::instance()->thread();
        const QString subDir = isGuiThread
            ? QStringLiteral("main")
            : QStringLiteral("worker_") + QString::number(registeredDiskCaches().workerSeq.fetch_add(1, std::memory_order_relaxed));
        const QString cacheDir = QDir(amuseicCacheRootDir()).filePath(QStringLiteral("qml_http_cache/") + subDir);
        QDir().mkpath(cacheDir);
        diskCache->setCacheDirectory(cacheDir);
        diskCache->setMaximumCacheSize(128ll * 1024ll * 1024ll);
        nam->setCache(diskCache);
        registeredDiskCaches().track(diskCache);
        return nam;
    }
};

bool amuseicWebpSupported() {
    static const bool supported = []() {
        for (const QByteArray &f : QImageReader::supportedImageFormats()) {
            if (f.compare("webp", Qt::CaseInsensitive) == 0) return true;
        }
        return false;
    }();
    return supported;
}

QUrl fallbackJpegUrl(const QUrl &url) {
    const QString raw = url.toString();
    if (raw.contains(QLatin1String("/image/thumb/gen/"))
        || raw.contains(QLatin1String("signature="))
        || raw.contains(QLatin1String("X-Amz-Signature="))) {
        return {};
    }
    const int qIdx = raw.indexOf(QLatin1Char('?'));
    const QString base = qIdx >= 0 ? raw.left(qIdx) : raw;
    const QString query = qIdx >= 0 ? raw.mid(qIdx) : QString();
    if (!base.endsWith(QLatin1String(".webp"), Qt::CaseInsensitive)) {
        return {};
    }
    QString stem = base.left(base.size() - 5);
    const int slashIdx = stem.lastIndexOf(QLatin1Char('/'));
    const QString lastSeg = slashIdx >= 0 ? stem.mid(slashIdx + 1) : stem;
    const int dashIdx = lastSeg.lastIndexOf(QLatin1Char('-'));
    bool hasQual = dashIdx > 0 && dashIdx + 1 < lastSeg.size()
        && std::all_of(lastSeg.begin() + dashIdx + 1, lastSeg.end(), [](QChar c) { return c.isDigit(); });
    if (!hasQual) stem.append(QLatin1String("-60"));
    stem.append(QLatin1String(".jpg"));
    return QUrl(stem + query);
}

QImage decodeImageBytes(const QByteArray &bytes, const QSize &targetSize, bool isMzstatic) {
    QBuffer buf;
    buf.setData(bytes);
    buf.open(QIODevice::ReadOnly);
    QImageReader reader(&buf);
    reader.setAutoTransform(true);
    const QSize orig = reader.size();
    if (orig.isValid() && targetSize.isValid() && !targetSize.isEmpty()) {
        if (!isMzstatic || orig.width() > targetSize.width() * 1.25 || orig.height() > targetSize.height() * 1.25) {
            QSize scaled = orig.scaled(targetSize, Qt::KeepAspectRatioByExpanding);
            if (scaled.width() < orig.width() && scaled.height() < orig.height()) {
                reader.setScaledSize(scaled);
            }
        }
    }
    QImage img = reader.read();
    if (!img.isNull()) {
        const QImage::Format desired = img.hasAlphaChannel()
            ? QImage::Format_RGBA8888_Premultiplied
            : QImage::Format_RGBX8888;
        if (img.format() != desired) {
            img = img.convertToFormat(desired);
        }
    }
    return img;
}

struct SharedArtworkTexKey {
    QQuickWindow *window = nullptr;
    QString url;
    int width = 0;
    int height = 0;

    bool operator==(const SharedArtworkTexKey &o) const {
        return window == o.window && width == o.width && height == o.height && url == o.url;
    }
};

inline size_t qHash(const SharedArtworkTexKey &k, size_t seed = 0) {
    return qHashMulti(seed, k.window, k.url, k.width, k.height);
}

class SharedArtworkTextureCache {
public:
    std::shared_ptr<QSGTexture> find(const SharedArtworkTexKey &key) {
        std::lock_guard<std::mutex> lock(m_mutex);
        auto it = m_entries.find(key);
        if (it == m_entries.end()) {
            return nullptr;
        }
        auto sp = it.value().lock();
        if (!sp) {
            m_entries.erase(it);
        }
        return sp;
    }

    void insert(const SharedArtworkTexKey &key, const std::shared_ptr<QSGTexture> &tex) {
        std::lock_guard<std::mutex> lock(m_mutex);
        if (m_entries.size() > 512) {
            for (auto it = m_entries.begin(); it != m_entries.end(); ) {
                if (it.value().expired()) {
                    it = m_entries.erase(it);
                } else {
                    ++it;
                }
            }
        }
        m_entries.insert(key, tex);
    }

private:
    std::mutex m_mutex;
    QHash<SharedArtworkTexKey, std::weak_ptr<QSGTexture>> m_entries;
};

SharedArtworkTextureCache &sharedArtworkTextureCache() {
    static SharedArtworkTextureCache cache;
    return cache;
}

class RoundedImageNode : public QSGGeometryNode {
public:
    ~RoundedImageNode() override = default;
    std::shared_ptr<QSGTexture> texture;
};
}

RoundedArtworkItem::RoundedArtworkItem(QQuickItem *parent) : QQuickItem(parent) {
    setFlag(ItemHasContents, true);
}

RoundedArtworkItem::~RoundedArtworkItem() {
    if (QPointer<QNetworkReply> r = m_reply) {
        m_reply.clear();
        r->disconnect(this);
        r->abort();
        r->deleteLater();
    }
}

bool RoundedArtworkItem::webpSupported() const {
    return amuseicWebpSupported();
}

void RoundedArtworkItem::setReady(bool r) {
    if (m_ready != r) {
        m_ready = r;
        emit readyChanged();
    }
}

void RoundedArtworkItem::setSource(const QUrl &url) {
    if (m_source == url) return;
    m_source = url;
    emit sourceChanged();
    startLoad();
}

void RoundedArtworkItem::setRadius(qreal r) {
    if (qFuzzyCompare(m_radius, r)) return;
    m_radius = r;
    emit radiusChanged();
    update();
}

void RoundedArtworkItem::setVerticalAlign(qreal align) {
    if (qFuzzyCompare(m_verticalAlign, align)) return;
    m_verticalAlign = align;
    emit verticalAlignChanged();
    update();
}

void RoundedArtworkItem::setSourceSize(const QSize &sz) {
    if (m_sourceSize == sz) return;
    const bool wasInvalid = !m_sourceSize.isValid() || m_sourceSize.isEmpty();
    m_sourceSize = sz;
    emit sourceSizeChanged();
    if (m_ready && m_imageSize.isValid()
        && m_imageSize.width() >= sz.width() && m_imageSize.height() >= sz.height()) {
        return;
    }
    if (wasInvalid && m_sourceSize.isValid() && !m_sourceSize.isEmpty() && !m_source.isEmpty()) {
        startLoad();
    }
}

void RoundedArtworkItem::setArtistPictures(bool artistPictures) {
    if (m_artistPictures == artistPictures) return;
    m_artistPictures = artistPictures;
    emit artistPicturesChanged();
    if (!m_source.isEmpty()) {
        startLoad();
    }
}

void RoundedArtworkItem::startLoad() {
    ++m_loadGen;
    if (QPointer<QNetworkReply> r = m_reply) {
        m_reply.clear();
        r->disconnect(this);
        r->abort();
        r->deleteLater();
    }
    if (m_source.isEmpty()) {
        m_image = QImage();
        m_imageSize = QSize();
        m_textureDirty = true;
        setReady(false);
        update();
        return;
    }

    const QSize targetSize = (m_sourceSize.isValid() && !m_sourceSize.isEmpty())
        ? m_sourceSize
        : QSize(240, 240);
    const quint64 gen = m_loadGen;
    const QString memKey = artworkMemKey(m_source, targetSize);

    QImage cachedImg;
    if (artworkMemoryCache().get(memKey, cachedImg)) {
        m_image = cachedImg;
        m_imageSize = cachedImg.size();
        m_textureDirty = true;
        setReady(true);
        update();
        return;
    }

    if (m_source.isLocalFile() || m_source.scheme() == QLatin1String("qrc")) {
        const QString path = m_source.isLocalFile()
            ? m_source.toLocalFile()
            : QStringLiteral(":") + m_source.path();
        QPointer<RoundedArtworkItem> self(this);
        artworkDecodePool()->start([self, path, targetSize, memKey, gen]() {
            QImageReader reader(path);
            reader.setAutoTransform(true);
            const QSize orig = reader.size();
            if (orig.isValid() && targetSize.isValid() && !targetSize.isEmpty()) {
                QSize scaled = orig.scaled(targetSize, Qt::KeepAspectRatioByExpanding);
                if (scaled.width() < orig.width() && scaled.height() < orig.height()) {
                    reader.setScaledSize(scaled);
                }
            }
            QImage img = reader.read();
            if (!img.isNull()) {
                const QImage::Format desired = img.hasAlphaChannel()
                    ? QImage::Format_RGBA8888_Premultiplied
                    : QImage::Format_RGBX8888;
                if (img.format() != desired) {
                    img = img.convertToFormat(desired);
                }
                artworkMemoryCache().insert(memKey, img);
            }
            if (QCoreApplication *app = QCoreApplication::instance()) {
                QMetaObject::invokeMethod(app, [self, img, gen]() {
                    if (!self || self->m_loadGen != gen || img.isNull()) return;
                    self->m_image = img;
                    self->m_imageSize = img.size();
                    self->m_textureDirty = true;
                    self->setReady(true);
                    self->update();
                }, Qt::QueuedConnection);
            }
        }, -1);
        return;
    }

    const QUrl srcUrl = m_source;
    const QUrl fbUrl = fallbackJpegUrl(srcUrl);
    const bool isMzstatic = srcUrl.toString().contains(QLatin1String("mzstatic.com"), Qt::CaseInsensitive);
    const bool artistPictures = m_artistPictures;
    QPointer<RoundedArtworkItem> self(this);
    artworkDecodePool()->start([self, srcUrl, fbUrl, targetSize, isMzstatic, memKey, gen, artistPictures]() {
        const QString srcKey = srcUrl.toString();
        const QString fbKey = fbUrl.isValid() ? fbUrl.toString() : QString();
        QByteArray bytes;
        if (!artworkEncodedCache().get(srcKey, bytes) && !fbKey.isEmpty()) {
            artworkEncodedCache().get(fbKey, bytes);
        }
        if (bytes.isEmpty()) {
            bytes = artworkDiskCache(artistPictures).read(srcKey);
            if (!bytes.isEmpty()) {
                artworkEncodedCache().insert(srcKey, bytes);
            } else if (!fbKey.isEmpty()) {
                bytes = artworkDiskCache(artistPictures).read(fbKey);
                if (!bytes.isEmpty()) {
                    artworkEncodedCache().insert(fbKey, bytes);
                }
            }
        }
        QImage img;
        if (!bytes.isEmpty()) {
            img = decodeImageBytes(bytes, targetSize, isMzstatic);
            if (!img.isNull()) {
                artworkMemoryCache().insert(memKey, img);
            }
        }
        if (QCoreApplication *app = QCoreApplication::instance()) {
            QMetaObject::invokeMethod(app, [self, img, srcUrl, gen]() {
                if (!self || self->m_loadGen != gen) return;
                if (!img.isNull()) {
                    self->m_image = img;
                    self->m_imageSize = img.size();
                    self->m_textureDirty = true;
                    self->setReady(true);
                    self->update();
                    return;
                }
                self->fetchNetwork(srcUrl, false, gen);
            }, Qt::QueuedConnection);
        }
    }, -1);
}

void RoundedArtworkItem::fetchNetwork(const QUrl &fetchUrl, bool isFallback, quint64 gen) {
    if (m_loadGen != gen) return;
    QQmlEngine *eng = qmlEngine(this);
    QNetworkAccessManager *nam = eng ? eng->networkAccessManager() : nullptr;
    if (!nam) return;

    QPointer<RoundedArtworkItem> self(this);
    artworkInFlight().fetch(nam, fetchUrl, m_artistPictures, [self, fetchUrl, isFallback, gen](const QByteArray &bytes, bool ok) {
        if (!self || self->m_loadGen != gen) return;
        if (!ok || bytes.isEmpty()) {
            if (!isFallback) {
                const QUrl fb = fallbackJpegUrl(fetchUrl);
                if (fb.isValid()) self->fetchNetwork(fb, true, gen);
            }
            return;
        }
        self->decodeAsync(bytes, fetchUrl, isFallback, gen);
    });
}

void RoundedArtworkItem::decodeAsync(const QByteArray &bytes, const QUrl &fetchUrl, bool isFallback, quint64 gen) {
    const QSize targetSize = (m_sourceSize.isValid() && !m_sourceSize.isEmpty())
        ? m_sourceSize
        : QSize(240, 240);
    const QString memKey = artworkMemKey(m_source, targetSize);
    const bool isMzstatic = fetchUrl.toString().contains(QLatin1String("mzstatic.com"), Qt::CaseInsensitive);
    QPointer<RoundedArtworkItem> self(this);
    artworkDecodePool()->start([self, bytes, targetSize, isMzstatic, fetchUrl, memKey, isFallback, gen]() {
        QImage img = decodeImageBytes(bytes, targetSize, isMzstatic);
        if (!img.isNull()) {
            artworkMemoryCache().insert(memKey, img);
        }
        if (QCoreApplication *app = QCoreApplication::instance()) {
            QMetaObject::invokeMethod(app, [self, img, fetchUrl, isFallback, gen]() {
                if (!self || self->m_loadGen != gen) return;
                if (img.isNull()) {
                    if (!isFallback) {
                        const QUrl fb = fallbackJpegUrl(fetchUrl);
                        if (fb.isValid()) self->fetchNetwork(fb, true, gen);
                    }
                    return;
                }
                self->m_image = img;
                self->m_imageSize = img.size();
                self->m_textureDirty = true;
                self->setReady(true);
                self->update();
            }, Qt::QueuedConnection);
        }
    }, -1);
}

QSGNode *RoundedArtworkItem::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *) {
    if (width() <= 0.0 || height() <= 0.0 || !window() || (m_image.isNull() && !oldNode)) {
        if (m_image.isNull() && m_ready && !m_source.isEmpty() && width() > 0.0 && height() > 0.0 && window()) {
            QMetaObject::invokeMethod(this, &RoundedArtworkItem::startLoad, Qt::QueuedConnection);
        }
        delete oldNode;
        return nullptr;
    }

    auto *node = static_cast<RoundedImageNode *>(oldNode);
    if (!node) {
        node = new RoundedImageNode();
        auto *mat = new QSGTextureMaterial();
        mat->setFiltering(QSGTexture::Linear);
        node->setMaterial(mat);
        node->setFlag(QSGNode::OwnsMaterial, true);
        node->setFlag(QSGNode::OwnsGeometry, true);
        m_textureDirty = true;
    }

    auto *mat = static_cast<QSGTextureMaterial *>(node->material());
    if (m_textureDirty || !node->texture) {
        if (m_image.isNull()) {
            if (m_ready && !m_source.isEmpty()) {
                QMetaObject::invokeMethod(this, &RoundedArtworkItem::startLoad, Qt::QueuedConnection);
            }
            delete node;
            return nullptr;
        }
        const QSize nextImgSize = m_image.size();
        const SharedArtworkTexKey texKey{window(), m_source.toString(), nextImgSize.width(), nextImgSize.height()};
        std::shared_ptr<QSGTexture> sharedTex = !texKey.url.isEmpty()
            ? sharedArtworkTextureCache().find(texKey)
            : nullptr;
        if (!sharedTex) {
            QQuickWindow::CreateTextureOptions texOpts = m_image.hasAlphaChannel()
                ? QQuickWindow::TextureHasAlphaChannel
                : QQuickWindow::TextureIsOpaque;
            texOpts |= QQuickWindow::TextureCanUseAtlas;
            QSGTexture *rawTex = window()->createTextureFromImage(m_image, texOpts);
            if (rawTex) {
                sharedTex = std::shared_ptr<QSGTexture>(rawTex);
                if (!texKey.url.isEmpty()) {
                    sharedArtworkTextureCache().insert(texKey, sharedTex);
                }
            }
        }
        node->texture = std::move(sharedTex);
        mat->setTexture(node->texture.get());
        m_imageSize = nextImgSize;
        m_image = QImage();
        m_textureDirty = false;
        node->markDirty(QSGNode::DirtyMaterial);
    }

    const QSize imgSize = m_imageSize;
    const QRectF subRect = node->texture ? node->texture->normalizedTextureSubRect() : QRectF(0.0, 0.0, 1.0, 1.0);
    const bool geomDirty = !node->geometry()
        || !qFuzzyCompare(m_lastGeomW, width())
        || !qFuzzyCompare(m_lastGeomH, height())
        || !qFuzzyCompare(m_lastGeomRadius, m_radius)
        || !qFuzzyCompare(m_lastGeomVertAlign, m_verticalAlign)
        || m_lastGeomImgSize != imgSize
        || m_lastGeomSubRect != subRect;
    if (!geomDirty) {
        return node;
    }
    m_lastGeomW = width();
    m_lastGeomH = height();
    m_lastGeomRadius = m_radius;
    m_lastGeomVertAlign = m_verticalAlign;
    m_lastGeomImgSize = imgSize;
    m_lastGeomSubRect = subRect;

    const float w = static_cast<float>(width());
    const float h = static_cast<float>(height());
    const float r = std::clamp(static_cast<float>(m_radius), 0.0f, std::min(w, h) * 0.5f);

    const float imgW = static_cast<float>(std::max(1, imgSize.width()));
    const float imgH = static_cast<float>(std::max(1, imgSize.height()));
    const float imgAspect = imgW / imgH;
    const float itemAspect = w / h;
    float uScale = 1.0f, vScale = 1.0f, uOff = 0.0f, vOff = 0.0f;
    if (imgAspect > itemAspect) {
        uScale = itemAspect / imgAspect;
        uOff = (1.0f - uScale) * 0.5f;
    } else if (imgAspect < itemAspect) {
        vScale = imgAspect / itemAspect;
        vOff = (1.0f - vScale) * static_cast<float>(std::clamp(m_verticalAlign, 0.0, 1.0));
    }

    constexpr int kMaxSegs = 24;
    const int segs = (r > 20.0f) ? kMaxSegs : 8;
    const int vCount = (r > 0.5f) ? ((4 * segs + 4) * 3) : 4;
    QSGGeometry *geom = node->geometry();
    if (!geom || geom->vertexCount() != vCount) {
        geom = new QSGGeometry(QSGGeometry::defaultAttributes_TexturedPoint2D(), vCount);
        node->setGeometry(geom);
    }
    auto *verts = geom->vertexDataAsTexturedPoint2D();
    const float subX = static_cast<float>(subRect.x());
    const float subY = static_cast<float>(subRect.y());
    const float subW = static_cast<float>(subRect.width());
    const float subH = static_cast<float>(subRect.height());
    auto setV = [&](int idx, float x, float y) {
        const float u = uOff + (x / w) * uScale;
        const float v = vOff + (y / h) * vScale;
        verts[idx].set(x, y, subX + u * subW, subY + v * subH);
    };

    if (r <= 0.5f) {
        geom->setDrawingMode(QSGGeometry::DrawTriangleStrip);
        setV(0, 0.0f, 0.0f);
        setV(1, 0.0f, h);
        setV(2, w, 0.0f);
        setV(3, w, h);
    } else {
        geom->setDrawingMode(QSGGeometry::DrawTriangles);
        const float cx0 = w * 0.5f;
        const float cy0 = h * 0.5f;
        const struct { float cx; float cy; float start; } corners[4] = {
            {w - r, h - r, 0.0f},
            {r,     h - r, static_cast<float>(M_PI * 0.5)},
            {r,     r,     static_cast<float>(M_PI)},
            {w - r, r,     static_cast<float>(M_PI * 1.5)},
        };
        std::array<std::pair<float, float>, 4 * (kMaxSegs + 1)> ring{};
        int ri = 0;
        for (const auto &c : corners) {
            for (int s = 0; s <= segs; ++s) {
                const float a = c.start + (static_cast<float>(M_PI * 0.5) * s) / segs;
                ring[ri++] = {c.cx + r * std::cos(a), c.cy + r * std::sin(a)};
            }
        }
        int vi = 0;
        for (int i = 0; i < ri; ++i) {
            const auto &p0 = ring[i];
            const auto &p1 = ring[(i + 1) % ri];
            setV(vi++, cx0, cy0);
            setV(vi++, p0.first, p0.second);
            setV(vi++, p1.first, p1.second);
        }
    }
    node->markDirty(QSGNode::DirtyGeometry);
    return node;
}


namespace {

struct SharedProviderGen {
    std::mutex mutex;
    QHash<const QSGTextureProvider *, uint64_t> gens;

    uint64_t bump(const QSGTextureProvider *p) {
        std::lock_guard<std::mutex> lock(mutex);
        return ++gens[p];
    }

    uint64_t get(const QSGTextureProvider *p) {
        std::lock_guard<std::mutex> lock(mutex);
        auto it = gens.find(p);
        if (it == gens.end()) {
            it = gens.insert(p, 1);
        }
        return it.value();
    }

    void erase(const QSGTextureProvider *p) {
        std::lock_guard<std::mutex> lock(mutex);
        gens.remove(p);
    }
};

SharedProviderGen &sharedProviderGen() {
    static SharedProviderGen s;
    return s;
}

struct KawaseUniformBlock {
    float uHalfPixel[2];
    float uOffset;
    float uSaturation;
    float uFlipY;
    float uFlipUvY;
    float uRadius;
    float uOpacity;
    float uItemSize[2];
    float _pad1[2];
    float uUvRect[4];
};

struct SharedKawaseKey {
    QRhi *rhi = nullptr;
    const QSGTextureProvider *provider = nullptr;
    int levels = 0;
    int blurKey = 0;

    bool operator==(const SharedKawaseKey &o) const {
        return rhi == o.rhi
            && provider == o.provider
            && levels == o.levels
            && blurKey == o.blurKey;
    }
};

inline size_t qHash(const SharedKawaseKey &k, size_t seed = 0) {
    return qHashMulti(seed, k.rhi, k.provider, k.levels, k.blurKey);
}

// Shared full-source Dual Kawase pyramid reused across multiple GlassBackdrop panels
// sampling sub-rects of the same backing layer (e.g. NavigationSidebar + LyricsDrawer + UpNextDrawer).
// Each panel then executes only 1 final upsample pass (applying its own UV sub-rect, saturation,
// and rounded-corner clip at full native resolution), staying 100% frame-synced.
class SharedKawasePyramid {
public:
    static constexpr int kMaxLevels = 4;

    explicit SharedKawasePyramid(QRhi *rhi)
        : m_rhi(rhi) {}

    ~SharedKawasePyramid() {
        releaseResources();
    }

    QRhiTexture *renderIfNeeded(
        QRhiCommandBuffer *cb,
        QRhiTexture *srcRhiTex,
        const QSize &srcTexSize,
        uint64_t curGen,
        int requestedLevels,
        float offset,
        float flipY,
        float flipUvY
    ) {
        if (!m_rhi || !cb || !srcRhiTex || srcTexSize.isEmpty()) {
            return nullptr;
        }
        if (!ensureInit()) {
            return nullptr;
        }
        ensurePyramid(srcTexSize);
        if (m_activeLevels <= 0 || !m_downPipeline || !m_upPipeline || !m_levelTex[0]) {
            return nullptr;
        }

        const int levels = std::clamp(requestedLevels, 1, m_activeLevels);
        if (m_hasValidFrame
            && m_lastRenderedSrcTex == srcRhiTex
            && m_lastRenderedGen == curGen
            && m_lastRenderedLevels == levels
            && std::abs(m_lastRenderedOffset - offset) < 1e-4f) {
            return m_levelTex[0].get();
        }

        if (m_boundSrcTex != srcRhiTex || !m_downSrb[0]) {
            m_downSrb[0].reset(m_rhi->newShaderResourceBindings());
            m_downSrb[0]->setBindings({
                QRhiShaderResourceBinding::uniformBuffer(
                    0,
                    QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                    m_downUbo[0].get()
                ),
                QRhiShaderResourceBinding::sampledTexture(
                    1,
                    QRhiShaderResourceBinding::FragmentStage,
                    srcRhiTex,
                    m_sampler.get()
                ),
            });
            if (!m_downSrb[0]->create()) {
                m_downSrb[0].reset();
                m_boundSrcTex = nullptr;
                return nullptr;
            }
            m_boundSrcTex = srcRhiTex;
        }

        QRhiResourceUpdateBatch *u = m_rhi->nextResourceUpdateBatch();
        for (int i = 0; i < levels; ++i) {
            const QSize dstSz = m_levelSizes[i];
            KawaseUniformBlock ubo = {};
            ubo.uHalfPixel[0] = 0.5f / static_cast<float>(std::max(1, dstSz.width()));
            ubo.uHalfPixel[1] = 0.5f / static_cast<float>(std::max(1, dstSz.height()));
            ubo.uOffset = offset;
            ubo.uSaturation = 1.0f;
            ubo.uFlipY = flipY;
            ubo.uFlipUvY = (i == 0) ? 1.0f : flipUvY;
            ubo.uRadius = 0.0f;
            ubo.uItemSize[0] = static_cast<float>(dstSz.width());
            ubo.uItemSize[1] = static_cast<float>(dstSz.height());
            ubo.uUvRect[0] = 0.0f;
            ubo.uUvRect[1] = 0.0f;
            ubo.uUvRect[2] = 1.0f;
            ubo.uUvRect[3] = 1.0f;
            u->updateDynamicBuffer(m_downUbo[i].get(), 0, sizeof(ubo), &ubo);
        }

        for (int i = levels - 1; i >= 1; --i) {
            const QSize dstSz = m_levelSizes[i - 1];
            KawaseUniformBlock ubo = {};
            ubo.uHalfPixel[0] = 0.5f / static_cast<float>(std::max(1, dstSz.width()));
            ubo.uHalfPixel[1] = 0.5f / static_cast<float>(std::max(1, dstSz.height()));
            ubo.uOffset = offset;
            ubo.uSaturation = 1.0f;
            ubo.uFlipY = flipY;
            ubo.uFlipUvY = flipUvY;
            ubo.uRadius = 0.0f;
            ubo.uItemSize[0] = static_cast<float>(dstSz.width());
            ubo.uItemSize[1] = static_cast<float>(dstSz.height());
            ubo.uUvRect[0] = 0.0f;
            ubo.uUvRect[1] = 0.0f;
            ubo.uUvRect[2] = 1.0f;
            ubo.uUvRect[3] = 1.0f;
            u->updateDynamicBuffer(m_upUbo[i].get(), 0, sizeof(ubo), &ubo);
        }
        cb->resourceUpdate(u);

        // Downsample: src -> L0 -> L1 -> ... -> L(levels-1)
        for (int i = 0; i < levels; ++i) {
            const QSize dstSz = m_levelSizes[i];
            cb->beginPass(m_levelRt[i].get(), Qt::transparent, {1.0f, 0});
            cb->setGraphicsPipeline(m_downPipeline.get());
            cb->setViewport(QRhiViewport(0, 0, dstSz.width(), dstSz.height()));
            cb->setShaderResources(m_downSrb[i].get());
            cb->draw(3);
            cb->endPass();
        }

        // Intermediate upsample: L(levels-1) -> ... -> L0
        // (The final L0 -> panel outRt pass runs per panel with its own UV sub-rect, saturation, and radius.)
        for (int i = levels - 1; i >= 1; --i) {
            const QSize dstSz = m_levelSizes[i - 1];
            cb->beginPass(m_levelRt[i - 1].get(), Qt::transparent, {1.0f, 0});
            cb->setGraphicsPipeline(m_upPipeline.get());
            cb->setViewport(QRhiViewport(0, 0, dstSz.width(), dstSz.height()));
            cb->setShaderResources(m_upSrb[i].get());
            cb->draw(3);
            cb->endPass();
        }

        m_hasValidFrame = true;
        m_lastRenderedSrcTex = srcRhiTex;
        m_lastRenderedGen = curGen;
        m_lastRenderedLevels = levels;
        m_lastRenderedOffset = offset;
        return m_levelTex[0].get();
    }

private:
    void releaseResources() {
        m_boundSrcTex = nullptr;
        m_lastRenderedSrcTex = nullptr;
        m_downPipeline.reset();
        m_upPipeline.reset();
        for (int i = 0; i < kMaxLevels; ++i) {
            m_downSrb[i].reset();
            m_upSrb[i].reset();
            m_downUbo[i].reset();
            m_upUbo[i].reset();
            m_levelRt[i].reset();
            m_levelRp[i].reset();
            m_levelTex[i].reset();
        }
        m_dummySrb.reset();
        m_dummyUbo.reset();
        m_dummyTex.reset();
        m_sampler.reset();
        m_pyramidBaseSize = QSize();
        m_activeLevels = 0;
        m_hasValidFrame = false;
    }

    bool ensureInit() {
        if (!m_sampler) {
            m_sampler.reset(m_rhi->newSampler(
                QRhiSampler::Linear,
                QRhiSampler::Linear,
                QRhiSampler::None,
                QRhiSampler::ClampToEdge,
                QRhiSampler::ClampToEdge
            ));
            if (!m_sampler->create()) {
                m_sampler.reset();
                return false;
            }
        }
        if (!m_vertShader.isValid()) {
            m_vertShader = loadQsbShader(QStringLiteral(":/shaders/kawase_quad.vert.qsb"));
            m_downFrag = loadQsbShader(QStringLiteral(":/shaders/kawase_down.frag.qsb"));
            m_upFrag = loadQsbShader(QStringLiteral(":/shaders/kawase_up.frag.qsb"));
        }
        if (!m_vertShader.isValid() || !m_downFrag.isValid() || !m_upFrag.isValid()) {
            return false;
        }
        if (!m_dummyUbo) {
            m_dummyUbo.reset(m_rhi->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(KawaseUniformBlock)));
            if (!m_dummyUbo->create()) {
                m_dummyUbo.reset();
                return false;
            }
        }
        if (!m_dummyTex) {
            m_dummyTex.reset(m_rhi->newTexture(QRhiTexture::RGBA8, QSize(4, 4), 1, QRhiTexture::RenderTarget));
            if (!m_dummyTex->create()) {
                m_dummyTex.reset();
                return false;
            }
        }
        if (!m_dummySrb) {
            m_dummySrb.reset(m_rhi->newShaderResourceBindings());
            m_dummySrb->setBindings({
                QRhiShaderResourceBinding::uniformBuffer(
                    0,
                    QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                    m_dummyUbo.get()
                ),
                QRhiShaderResourceBinding::sampledTexture(
                    1,
                    QRhiShaderResourceBinding::FragmentStage,
                    m_dummyTex.get(),
                    m_sampler.get()
                ),
            });
            if (!m_dummySrb->create()) {
                m_dummySrb.reset();
                return false;
            }
        }
        return true;
    }

    void ensurePyramid(const QSize &baseSize) {
        const int alignedW = std::max(16, ((baseSize.width() + 15) / 16) * 16);
        const int alignedH = std::max(16, ((baseSize.height() + 15) / 16) * 16);
        const QSize alignedBase(alignedW, alignedH);
        if (m_pyramidBaseSize == alignedBase && m_activeLevels > 0 && m_downPipeline && m_upPipeline) {
            return;
        }
        m_pyramidBaseSize = alignedBase;
        m_boundSrcTex = nullptr;
        m_lastRenderedSrcTex = nullptr;
        m_hasValidFrame = false;

        m_downPipeline.reset();
        m_upPipeline.reset();
        for (int i = 0; i < kMaxLevels; ++i) {
            m_downSrb[i].reset();
            m_upSrb[i].reset();
            m_levelRt[i].reset();
            m_levelRp[i].reset();
            m_levelTex[i].reset();
        }

        auto failPyramid = [this]() {
            m_downPipeline.reset();
            m_upPipeline.reset();
            for (int i = 0; i < kMaxLevels; ++i) {
                m_downSrb[i].reset();
                m_upSrb[i].reset();
                m_levelRt[i].reset();
                m_levelRp[i].reset();
                m_levelTex[i].reset();
            }
            m_activeLevels = 0;
            m_pyramidBaseSize = QSize();
        };

        int levels = 0;
        int w = alignedW;
        int h = alignedH;
        for (int i = 0; i < kMaxLevels; ++i) {
            w = std::max(1, w / 2);
            h = std::max(1, h / 2);
            m_levelSizes[i] = QSize(w, h);
            levels = i + 1;

            m_levelTex[i].reset(m_rhi->newTexture(
                QRhiTexture::RGBA8,
                m_levelSizes[i],
                1,
                QRhiTexture::RenderTarget
            ));
            if (!m_levelTex[i]->create()) {
                failPyramid();
                return;
            }

            QRhiTextureRenderTargetDescription rtDesc(QRhiColorAttachment(m_levelTex[i].get()));
            m_levelRt[i].reset(m_rhi->newTextureRenderTarget(rtDesc));
            m_levelRp[i].reset(m_levelRt[i]->newCompatibleRenderPassDescriptor());
            if (!m_levelRp[i]) {
                failPyramid();
                return;
            }
            m_levelRt[i]->setRenderPassDescriptor(m_levelRp[i].get());
            if (!m_levelRt[i]->create()) {
                failPyramid();
                return;
            }

            if (!m_downUbo[i]) {
                m_downUbo[i].reset(m_rhi->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(KawaseUniformBlock)));
                if (!m_downUbo[i]->create()) {
                    m_downUbo[i].reset();
                    failPyramid();
                    return;
                }
            }
            if (!m_upUbo[i]) {
                m_upUbo[i].reset(m_rhi->newBuffer(QRhiBuffer::Dynamic, QRhiBuffer::UniformBuffer, sizeof(KawaseUniformBlock)));
                if (!m_upUbo[i]->create()) {
                    m_upUbo[i].reset();
                    failPyramid();
                    return;
                }
            }
            if (w <= 8 || h <= 8) {
                break;
            }
        }
        m_activeLevels = levels;

        m_downSrb[0].reset();
        for (int i = 1; i < m_activeLevels; ++i) {
            m_downSrb[i].reset(m_rhi->newShaderResourceBindings());
            m_downSrb[i]->setBindings({
                QRhiShaderResourceBinding::uniformBuffer(
                    0,
                    QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                    m_downUbo[i].get()
                ),
                QRhiShaderResourceBinding::sampledTexture(
                    1,
                    QRhiShaderResourceBinding::FragmentStage,
                    m_levelTex[i - 1].get(),
                    m_sampler.get()
                ),
            });
            if (!m_downSrb[i]->create()) {
                failPyramid();
                return;
            }
        }
        for (int i = 1; i < m_activeLevels; ++i) {
            m_upSrb[i].reset(m_rhi->newShaderResourceBindings());
            m_upSrb[i]->setBindings({
                QRhiShaderResourceBinding::uniformBuffer(
                    0,
                    QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                    m_upUbo[i].get()
                ),
                QRhiShaderResourceBinding::sampledTexture(
                    1,
                    QRhiShaderResourceBinding::FragmentStage,
                    m_levelTex[i].get(),
                    m_sampler.get()
                ),
            });
            if (!m_upSrb[i]->create()) {
                failPyramid();
                return;
            }
        }

        m_downPipeline.reset(m_rhi->newGraphicsPipeline());
        m_downPipeline->setShaderStages({
            {QRhiShaderStage::Vertex, m_vertShader},
            {QRhiShaderStage::Fragment, m_downFrag},
        });
        m_downPipeline->setVertexInputLayout(QRhiVertexInputLayout());
        m_downPipeline->setShaderResourceBindings(m_dummySrb.get());
        m_downPipeline->setRenderPassDescriptor(m_levelRp[0].get());
        if (!m_downPipeline->create()) {
            failPyramid();
            return;
        }

        m_upPipeline.reset(m_rhi->newGraphicsPipeline());
        m_upPipeline->setShaderStages({
            {QRhiShaderStage::Vertex, m_vertShader},
            {QRhiShaderStage::Fragment, m_upFrag},
        });
        m_upPipeline->setVertexInputLayout(QRhiVertexInputLayout());
        m_upPipeline->setShaderResourceBindings(m_dummySrb.get());
        m_upPipeline->setRenderPassDescriptor(m_levelRp[0].get());
        if (!m_upPipeline->create()) {
            failPyramid();
            return;
        }
    }

    QRhi *m_rhi = nullptr;
    std::unique_ptr<QRhiSampler> m_sampler;
    QShader m_vertShader;
    QShader m_downFrag;
    QShader m_upFrag;

    std::unique_ptr<QRhiBuffer> m_dummyUbo;
    std::unique_ptr<QRhiTexture> m_dummyTex;
    std::unique_ptr<QRhiShaderResourceBindings> m_dummySrb;
    std::unique_ptr<QRhiGraphicsPipeline> m_downPipeline;
    std::unique_ptr<QRhiGraphicsPipeline> m_upPipeline;

    QSize m_pyramidBaseSize;
    int m_activeLevels = 0;
    std::array<QSize, kMaxLevels> m_levelSizes{};
    std::array<std::unique_ptr<QRhiTexture>, kMaxLevels> m_levelTex;
    std::array<std::unique_ptr<QRhiTextureRenderTarget>, kMaxLevels> m_levelRt;
    std::array<std::unique_ptr<QRhiRenderPassDescriptor>, kMaxLevels> m_levelRp;
    std::array<std::unique_ptr<QRhiBuffer>, kMaxLevels> m_downUbo;
    std::array<std::unique_ptr<QRhiBuffer>, kMaxLevels> m_upUbo;
    std::array<std::unique_ptr<QRhiShaderResourceBindings>, kMaxLevels> m_downSrb;
    std::array<std::unique_ptr<QRhiShaderResourceBindings>, kMaxLevels> m_upSrb;

    QRhiTexture *m_boundSrcTex = nullptr;
    QRhiTexture *m_lastRenderedSrcTex = nullptr;
    uint64_t m_lastRenderedGen = 0;
    int m_lastRenderedLevels = 0;
    float m_lastRenderedOffset = 0.0f;
    bool m_hasValidFrame = false;
};

struct SharedKawaseCache {
    std::mutex mutex;
    QHash<SharedKawaseKey, std::weak_ptr<SharedKawasePyramid>> entries;

    std::shared_ptr<SharedKawasePyramid> acquire(const SharedKawaseKey &key) {
        std::lock_guard<std::mutex> lock(mutex);
        auto it = entries.find(key);
        if (it != entries.end()) {
            if (auto sp = it.value().lock()) {
                return sp;
            }
        }
        auto sp = std::make_shared<SharedKawasePyramid>(key.rhi);
        entries.insert(key, sp);
        return sp;
    }

    void pruneExpired() {
        std::lock_guard<std::mutex> lock(mutex);
        for (auto it = entries.begin(); it != entries.end(); ) {
            if (it.value().expired()) {
                it = entries.erase(it);
            } else {
                ++it;
            }
        }
    }
};

SharedKawaseCache &sharedKawaseCache() {
    static SharedKawaseCache s;
    return s;
}

class DualKawaseRenderNode : public QSGRenderNode {
public:
    explicit DualKawaseRenderNode(std::shared_ptr<std::atomic<bool>> armed)
        : m_armed(std::move(armed)) {}

    ~DualKawaseRenderNode() override {
        releaseResources();
    }

    RenderingFlags flags() const override {
        return BoundedRectRendering | NoExternalRendering;
    }

    StateFlags changedStates() const override {
        return ViewportState | ScissorState;
    }

    QRectF rect() const override {
        return QRectF(0.0, 0.0, m_itemWidth, m_itemHeight);
    }

    void sync(DualKawaseRhiBackdrop *backdrop) {
        m_window = backdrop->window();
        const double nextDpr = (m_window && m_window->effectiveDevicePixelRatio() > 0.0)
            ? m_window->effectiveDevicePixelRatio()
            : 1.0;
        const double nextBlur = backdrop->blurStrength();
        const double nextSat = backdrop->saturation();
        const int nextIter = std::clamp(backdrop->iterations(), 1, kMaxLevels);
        const double nextRadius = std::max(0.0, backdrop->cornerRadius());
        const double nextItemW = std::max(1.0, backdrop->width());
        const double nextItemH = std::max(1.0, backdrop->height());
        if (!qFuzzyCompare(m_dpr, nextDpr)
            || !qFuzzyCompare(m_blurStrength, nextBlur)
            || !qFuzzyCompare(m_saturation, nextSat)
            || m_iterations != nextIter
            || !qFuzzyCompare(m_cornerRadius, nextRadius)
            || !qFuzzyCompare(m_itemWidth, nextItemW)
            || !qFuzzyCompare(m_itemHeight, nextItemH)) {
            m_dpr = nextDpr;
            m_blurStrength = nextBlur;
            m_saturation = nextSat;
            m_iterations = nextIter;
            m_cornerRadius = nextRadius;
            m_itemWidth = nextItemW;
            m_itemHeight = nextItemH;
            m_paramsDirty = true;
        }

        QQuickItem *srcItem = backdrop->textureSource();
        const QRectF nextSrcRect = backdrop->sourceRect();
        float nextU0 = 0.0f;
        float nextV0 = 0.0f;
        float nextUw = 1.0f;
        float nextVh = 1.0f;
        if (srcItem && nextSrcRect.width() > 0.0 && nextSrcRect.height() > 0.0
            && srcItem->width() > 0.0 && srcItem->height() > 0.0) {
            nextU0 = std::clamp(static_cast<float>(nextSrcRect.x() / srcItem->width()), 0.0f, 1.0f);
            nextV0 = std::clamp(static_cast<float>(nextSrcRect.y() / srcItem->height()), 0.0f, 1.0f);
            nextUw = std::clamp(static_cast<float>(nextSrcRect.width() / srcItem->width()), 1e-4f, 1.0f - nextU0);
            nextVh = std::clamp(static_cast<float>(nextSrcRect.height() / srcItem->height()), 1e-4f, 1.0f - nextV0);
        }
        if (std::abs(m_uvU0 - nextU0) > 1e-5f
            || std::abs(m_uvV0 - nextV0) > 1e-5f
            || std::abs(m_uvUw - nextUw) > 1e-5f
            || std::abs(m_uvVh - nextVh) > 1e-5f) {
            m_uvU0 = nextU0;
            m_uvV0 = nextV0;
            m_uvUw = nextUw;
            m_uvVh = nextVh;
            m_paramsDirty = true;
        }

        QSGTextureProvider *provider = (srcItem && srcItem->isTextureProvider())
            ? srcItem->textureProvider()
            : nullptr;

        if (provider != m_connectedProvider) {
            if (m_providerConn) {
                QObject::disconnect(m_providerConn);
            }
            if (m_providerDestroyedConn) {
                QObject::disconnect(m_providerDestroyedConn);
            }
            m_connectedProvider = provider;
            m_boundSrcTex = nullptr;
            m_downSrb[0].reset();
            m_sharedPyramid.reset();
            m_sharedKey = SharedKawaseKey{};
            m_sharedFinalSrb.reset();
            m_boundSharedL0Tex = nullptr;
            m_paramsDirty = true;
            if (provider) {
                auto armedPtr = m_armed;
                const QSGTextureProvider *rawProvider = provider;
                m_providerConn = QObject::connect(
                    provider,
                    &QSGTextureProvider::textureChanged,
                    provider,
                    [rawProvider, armedPtr]() {
                        sharedProviderGen().bump(rawProvider);
                        if (armedPtr) {
                            armedPtr->store(true, std::memory_order_release);
                        }
                    },
                    Qt::DirectConnection
                );
                m_providerDestroyedConn = QObject::connect(
                    provider,
                    &QObject::destroyed,
                    provider,
                    [rawProvider]() {
                        sharedProviderGen().erase(rawProvider);
                    },
                    Qt::DirectConnection
                );
            }
        }
    }

    // Runs AFTER QSGRenderer::preprocess() has updated all QSGLayers (scrollViewportContainer
    // and any nested Artist-page ShaderEffectSources) and BEFORE cb->beginPass(mainRt).
    // No dynTex->updateTexture() call is needed, giving exact 0-frame-lag sync with zero
    // re-entrancy and full SharedKawasePyramid reuse across all GlassBackdrop panels.
    void prepare() override {
        m_canRender = false;
        m_finalSrb = nullptr;

        QRhi *r = m_window ? m_window->rhi() : nullptr;
        QRhiCommandBuffer *cb = commandBuffer();
        QRhiRenderTarget *rt = renderTarget();
        if (!r || !cb || !rt) {
            return;
        }
        const float op = static_cast<float>(std::clamp(inheritedOpacity(), 0.0, 1.0));
        if (op <= 0.001f) {
            return;
        }

        if (m_rhi != r) {
            releaseRhiResources();
            m_rhi = r;
        }
        if (!ensureCoreResources()) {
            return;
        }

        QRhiTexture *srcRhiTex = nullptr;
        QSize srcTexSize;
        if (m_connectedProvider) {
            if (QSGTexture *sgTex = m_connectedProvider->texture()) {
                if (sgTex->isAtlasTexture()) {
                    QRhiResourceUpdateBatch *atlasBatch = m_rhi->nextResourceUpdateBatch();
                    if (QSGTexture *standalone = sgTex->removedFromAtlas(atlasBatch)) {
                        sgTex = standalone;
                    }
                    cb->resourceUpdate(atlasBatch);
                }
                if (QRhiTexture *tex = sgTex->rhiTexture()) {
                    if (!sgTex->textureSize().isEmpty()) {
                        srcRhiTex = tex;
                        srcTexSize = sgTex->textureSize();
                    }
                }
            }
        }
        if (!srcRhiTex || srcTexSize.isEmpty()) {
            m_boundSrcTex = nullptr;
            m_downSrb[0].reset();
            return;
        }

        const QSize rtPx = rt->pixelSize();
        if (rtPx.isEmpty()) {
            return;
        }
        // Project item bounds through projectionMatrix() * matrix() so viewport coordinates
        // are exact whether rendering to the main swapchain (DPR-scaled) or an offscreen
        // QSGDefaultLayer (e.g. a parent with layer.enabled / MultiEffect padding / scale).
        const QMatrix4x4 proj = projectionMatrix() ? *projectionMatrix() : QMatrix4x4();
        const QMatrix4x4 mv = matrix() ? *matrix() : QMatrix4x4();
        const QMatrix4x4 mvp = proj * mv;
        const QVector4D c0 = mvp * QVector4D(0.0f, 0.0f, 0.0f, 1.0f);
        const QVector4D c1 = mvp * QVector4D(static_cast<float>(m_itemWidth), static_cast<float>(m_itemHeight), 0.0f, 1.0f);
        if (std::abs(c0.w()) < 1e-6f || std::abs(c1.w()) < 1e-6f) {
            return;
        }
        const float ndcX0 = c0.x() / c0.w();
        const float ndcY0 = c0.y() / c0.w();
        const float ndcX1 = c1.x() / c1.w();
        const float ndcY1 = c1.y() / c1.w();
        const float ySign = m_rhi->isYUpInNDC() ? 1.0f : -1.0f;
        const float pxX0 = (ndcX0 * 0.5f + 0.5f) * static_cast<float>(rtPx.width());
        const float pxX1 = (ndcX1 * 0.5f + 0.5f) * static_cast<float>(rtPx.width());
        const float pxY0 = (ndcY0 * ySign * 0.5f + 0.5f) * static_cast<float>(rtPx.height());
        const float pxY1 = (ndcY1 * ySign * 0.5f + 0.5f) * static_cast<float>(rtPx.height());
        const float vpX = std::min(pxX0, pxX1);
        const float vpY = std::min(pxY0, pxY1);
        const float wPx = std::abs(pxX1 - pxX0);
        const float hPx = std::abs(pxY1 - pxY0);
        if (wPx < 1.0f || hPx < 1.0f) {
            return;
        }
        const QSize outSize(std::max(1, static_cast<int>(std::lround(wPx))),
                            std::max(1, static_cast<int>(std::lround(hPx))));
        // QRhiViewport always uses OpenGL bottom-left origin across all backends (Metal/VK/D3D/GL).
        m_finalViewport = QRhiViewport(vpX, vpY, wPx, hPx);
        m_rtPixelSize = rtPx;
        const float dpr = wPx / std::max(1.0f, static_cast<float>(m_itemWidth));

        ensureFinalPipeline(rt);
        if (!m_finalUpPipeline) {
            return;
        }

        m_srcRhiTex = srcRhiTex;
        m_srcTexSize = srcTexSize;
        const uint64_t curGen = m_connectedProvider ? sharedProviderGen().get(m_connectedProvider.data()) : 0;
        const bool isSubRect = (m_uvUw < 0.9999f || m_uvVh < 0.9999f || m_uvU0 > 1e-4f || m_uvV0 > 1e-4f);
        const int requestedLevels = std::clamp(m_iterations, 1, kMaxLevels);
        const int blurKey = static_cast<int>(std::lround(std::clamp(m_blurStrength, 0.1, 1.5) * 100.0));

        if (isSubRect && m_connectedProvider) {
            const SharedKawaseKey nextKey{m_rhi, m_connectedProvider.data(), requestedLevels, blurKey};
            if (!m_sharedPyramid || !(m_sharedKey == nextKey)) {
                m_sharedPyramid = sharedKawaseCache().acquire(nextKey);
                m_sharedKey = nextKey;
                m_sharedFinalSrb.reset();
                m_boundSharedL0Tex = nullptr;
            }
        } else if (m_sharedPyramid) {
            m_sharedPyramid.reset();
            m_sharedKey = SharedKawaseKey{};
            m_sharedFinalSrb.reset();
            m_boundSharedL0Tex = nullptr;
        }

        const bool useShared = isSubRect && m_sharedPyramid && m_sharedPyramid.use_count() >= 2;
        const float flipY = m_rhi->isYUpInNDC() ? 1.0f : -1.0f;
        const float flipUvY = m_rhi->isYUpInFramebuffer() ? 0.0f : 1.0f;
        const bool targetInvertedY = ((ndcY0 - ndcY1) * ySign) < 0.0f;
        const float finalFlipY = targetInvertedY ? -flipY : flipY;
        const float offset = 1.0f + std::clamp(static_cast<float>(m_blurStrength), 0.1f, 1.5f) * 1.35f;
        const float scaledRadius = static_cast<float>(m_cornerRadius) * dpr;

        if (useShared) {
            if (m_activeLevels > 0) {
                releaseLocalPyramid();
            }
            QRhiTexture *sharedL0 = m_sharedPyramid->renderIfNeeded(
                cb,
                srcRhiTex,
                srcTexSize,
                curGen,
                requestedLevels,
                offset,
                flipY,
                flipUvY
            );
            if (sharedL0) {
                if (!m_sharedFinalUbo) {
                    m_sharedFinalUbo.reset(m_rhi->newBuffer(
                        QRhiBuffer::Dynamic,
                        QRhiBuffer::UniformBuffer,
                        sizeof(KawaseUniformBlock)
                    ));
                    if (!m_sharedFinalUbo->create()) {
                        m_sharedFinalUbo.reset();
                        return;
                    }
                }
                if (m_boundSharedL0Tex != sharedL0 || !m_sharedFinalSrb) {
                    m_sharedFinalSrb.reset(m_rhi->newShaderResourceBindings());
                    m_sharedFinalSrb->setBindings({
                        QRhiShaderResourceBinding::uniformBuffer(
                            0,
                            QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                            m_sharedFinalUbo.get()
                        ),
                        QRhiShaderResourceBinding::sampledTexture(
                            1,
                            QRhiShaderResourceBinding::FragmentStage,
                            sharedL0,
                            m_sampler.get()
                        ),
                    });
                    if (!m_sharedFinalSrb->create()) {
                        m_sharedFinalSrb.reset();
                        m_boundSharedL0Tex = nullptr;
                        return;
                    }
                    m_boundSharedL0Tex = sharedL0;
                }

                KawaseUniformBlock ubo = {};
                const float uvY = (flipUvY > 0.5f) ? m_uvV0 : (1.0f - m_uvV0 - m_uvVh);
                ubo.uHalfPixel[0] = (0.5f / static_cast<float>(std::max(1, outSize.width()))) * m_uvUw;
                ubo.uHalfPixel[1] = (0.5f / static_cast<float>(std::max(1, outSize.height()))) * m_uvVh;
                ubo.uOffset = offset;
                ubo.uSaturation = static_cast<float>(m_saturation);
                ubo.uFlipY = finalFlipY;
                ubo.uFlipUvY = flipUvY;
                ubo.uRadius = (scaledRadius > 0.0f) ? scaledRadius : 0.0f;
                ubo.uOpacity = op;
                ubo.uItemSize[0] = static_cast<float>(outSize.width());
                ubo.uItemSize[1] = static_cast<float>(outSize.height());
                ubo.uUvRect[0] = m_uvU0;
                ubo.uUvRect[1] = uvY;
                ubo.uUvRect[2] = m_uvUw;
                ubo.uUvRect[3] = m_uvVh;

                QRhiResourceUpdateBatch *u = m_rhi->nextResourceUpdateBatch();
                u->updateDynamicBuffer(m_sharedFinalUbo.get(), 0, sizeof(ubo), &ubo);
                cb->resourceUpdate(u);

                m_lastOutSize = outSize;
                m_boundSrcTex = srcRhiTex;
                m_hasValidFrame = true;
                m_paramsDirty = false;
                m_lastRenderedGen = curGen;
                m_usedSharedLastFrame = true;
                m_finalSrb = m_sharedFinalSrb.get();
                m_canRender = true;
                return;
            }
        }

        // Single-panel or non-subrect fallback: maintain a local blur pyramid sized to outSize.
        ensurePyramid(outSize);
        if (m_activeLevels <= 0 || !m_downPipeline || !m_upPipeline) {
            return;
        }

        const bool needLocalPyramidPass = !m_hasValidFrame
            || m_lastOutSize != outSize
            || m_paramsDirty
            || m_usedSharedLastFrame
            || m_boundSrcTex != m_srcRhiTex
            || curGen != m_lastRenderedGen;

        if (m_boundSrcTex != m_srcRhiTex || !m_downSrb[0]) {
            m_downSrb[0].reset(m_rhi->newShaderResourceBindings());
            m_downSrb[0]->setBindings({
                QRhiShaderResourceBinding::uniformBuffer(
                    0,
                    QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                    m_downUbo[0].get()
                ),
                QRhiShaderResourceBinding::sampledTexture(
                    1,
                    QRhiShaderResourceBinding::FragmentStage,
                    m_srcRhiTex,
                    m_sampler.get()
                ),
            });
            if (!m_downSrb[0]->create()) {
                m_downSrb[0].reset();
                m_boundSrcTex = nullptr;
                return;
            }
            m_boundSrcTex = m_srcRhiTex;
        }

        const int levels = std::clamp(m_iterations, 1, m_activeLevels);
        QRhiResourceUpdateBatch *u = m_rhi->nextResourceUpdateBatch();

        if (needLocalPyramidPass) {
            for (int i = 0; i < levels; ++i) {
                const QSize dstSz = m_levelSizes[i];
                KawaseUniformBlock ubo = {};
                if (i == 0) {
                    ubo.uUvRect[0] = m_uvU0;
                    ubo.uUvRect[1] = m_uvV0;
                    ubo.uUvRect[2] = m_uvUw;
                    ubo.uUvRect[3] = m_uvVh;
                    ubo.uHalfPixel[0] = (0.5f / static_cast<float>(std::max(1, dstSz.width()))) * m_uvUw;
                    ubo.uHalfPixel[1] = (0.5f / static_cast<float>(std::max(1, dstSz.height()))) * m_uvVh;
                } else {
                    ubo.uUvRect[0] = 0.0f;
                    ubo.uUvRect[1] = 0.0f;
                    ubo.uUvRect[2] = 1.0f;
                    ubo.uUvRect[3] = 1.0f;
                    ubo.uHalfPixel[0] = 0.5f / static_cast<float>(std::max(1, dstSz.width()));
                    ubo.uHalfPixel[1] = 0.5f / static_cast<float>(std::max(1, dstSz.height()));
                }
                ubo.uOffset = offset;
                ubo.uSaturation = 1.0f;
                ubo.uFlipY = flipY;
                ubo.uFlipUvY = (i == 0) ? 1.0f : flipUvY;
                ubo.uRadius = 0.0f;
                ubo.uOpacity = 1.0f;
                ubo.uItemSize[0] = static_cast<float>(dstSz.width());
                ubo.uItemSize[1] = static_cast<float>(dstSz.height());
                u->updateDynamicBuffer(m_downUbo[i].get(), 0, sizeof(ubo), &ubo);
            }

            for (int i = levels - 1; i >= 1; --i) {
                const QSize dstSz = m_levelSizes[i - 1];
                KawaseUniformBlock ubo = {};
                ubo.uHalfPixel[0] = 0.5f / static_cast<float>(std::max(1, dstSz.width()));
                ubo.uHalfPixel[1] = 0.5f / static_cast<float>(std::max(1, dstSz.height()));
                ubo.uOffset = offset;
                ubo.uSaturation = 1.0f;
                ubo.uFlipY = flipY;
                ubo.uFlipUvY = flipUvY;
                ubo.uRadius = 0.0f;
                ubo.uOpacity = 1.0f;
                ubo.uItemSize[0] = static_cast<float>(dstSz.width());
                ubo.uItemSize[1] = static_cast<float>(dstSz.height());
                ubo.uUvRect[0] = 0.0f;
                ubo.uUvRect[1] = 0.0f;
                ubo.uUvRect[2] = 1.0f;
                ubo.uUvRect[3] = 1.0f;
                u->updateDynamicBuffer(m_upUbo[i].get(), 0, sizeof(ubo), &ubo);
            }
        }

        // Always upload final upsample UBO (samples L0 into main render pass in render())
        {
            KawaseUniformBlock ubo = {};
            ubo.uHalfPixel[0] = 0.5f / static_cast<float>(std::max(1, outSize.width()));
            ubo.uHalfPixel[1] = 0.5f / static_cast<float>(std::max(1, outSize.height()));
            ubo.uOffset = offset;
            ubo.uSaturation = static_cast<float>(m_saturation);
            ubo.uFlipY = finalFlipY;
            ubo.uFlipUvY = flipUvY;
            ubo.uRadius = (scaledRadius > 0.0f) ? scaledRadius : 0.0f;
            ubo.uOpacity = op;
            ubo.uItemSize[0] = static_cast<float>(outSize.width());
            ubo.uItemSize[1] = static_cast<float>(outSize.height());
            ubo.uUvRect[0] = 0.0f;
            ubo.uUvRect[1] = 0.0f;
            ubo.uUvRect[2] = 1.0f;
            ubo.uUvRect[3] = 1.0f;
            u->updateDynamicBuffer(m_upUbo[0].get(), 0, sizeof(ubo), &ubo);
        }

        cb->resourceUpdate(u);

        if (needLocalPyramidPass) {
            for (int i = 0; i < levels; ++i) {
                const QSize dstSz = m_levelSizes[i];
                cb->beginPass(m_levelRt[i].get(), Qt::transparent, {1.0f, 0});
                cb->setGraphicsPipeline(m_downPipeline.get());
                cb->setViewport(QRhiViewport(0, 0, dstSz.width(), dstSz.height()));
                cb->setShaderResources(m_downSrb[i].get());
                cb->draw(3);
                cb->endPass();
            }
            for (int i = levels - 1; i >= 1; --i) {
                const QSize dstSz = m_levelSizes[i - 1];
                cb->beginPass(m_levelRt[i - 1].get(), Qt::transparent, {1.0f, 0});
                cb->setGraphicsPipeline(m_upPipeline.get());
                cb->setViewport(QRhiViewport(0, 0, dstSz.width(), dstSz.height()));
                cb->setShaderResources(m_upSrb[i].get());
                cb->draw(3);
                cb->endPass();
            }
        }

        m_lastOutSize = outSize;
        m_hasValidFrame = true;
        m_paramsDirty = false;
        m_lastRenderedGen = curGen;
        m_usedSharedLastFrame = false;
        m_finalSrb = m_upSrb[0].get();
        m_canRender = true;
    }

    void render(const RenderState *state) override {
        if (!m_canRender || !m_finalUpPipeline || !m_finalSrb) {
            return;
        }
        QRhiCommandBuffer *cb = commandBuffer();
        if (!cb) {
            return;
        }
        const auto vp = m_finalViewport.viewport();
        int sx0 = static_cast<int>(std::floor(vp[0]));
        int sy0 = static_cast<int>(std::floor(vp[1]));
        int sx1 = static_cast<int>(std::ceil(vp[0] + vp[2]));
        int sy1 = static_cast<int>(std::ceil(vp[1] + vp[3]));
        if (state && state->scissorEnabled()) {
            const QRect sr = state->scissorRect();
            sx0 = std::max(sx0, sr.x());
            sy0 = std::max(sy0, sr.y());
            sx1 = std::min(sx1, sr.x() + sr.width());
            sy1 = std::min(sy1, sr.y() + sr.height());
        }
        sx0 = std::max(0, sx0);
        sy0 = std::max(0, sy0);
        sx1 = std::min(m_rtPixelSize.width(), sx1);
        sy1 = std::min(m_rtPixelSize.height(), sy1);
        if (sx1 <= sx0 || sy1 <= sy0) {
            return;
        }

        cb->setGraphicsPipeline(m_finalUpPipeline.get());
        cb->setViewport(m_finalViewport);
        cb->setScissor(QRhiScissor(sx0, sy0, sx1 - sx0, sy1 - sy0));
        cb->setShaderResources(m_finalSrb);
        cb->draw(3);
    }

    void releaseResources() override {
        if (m_providerConn) {
            QObject::disconnect(m_providerConn);
        }
        if (m_providerDestroyedConn) {
            QObject::disconnect(m_providerDestroyedConn);
        }
        m_connectedProvider = nullptr;
        releaseRhiResources();
    }

private:
    static constexpr int kMaxLevels = 4;

    void releaseLocalPyramid() {
        m_downPipeline.reset();
        m_upPipeline.reset();
        for (int i = 0; i < kMaxLevels; ++i) {
            m_downSrb[i].reset();
            m_upSrb[i].reset();
            m_downUbo[i].reset();
            m_upUbo[i].reset();
            m_levelRt[i].reset();
            m_levelRp[i].reset();
            m_levelTex[i].reset();
        }
        m_pyramidBaseSize = QSize();
        m_activeLevels = 0;
    }

    void releaseRhiResources() {
        m_boundSrcTex = nullptr;
        m_srcRhiTex = nullptr;
        m_sharedPyramid.reset();
        m_sharedKey = SharedKawaseKey{};
        m_sharedFinalSrb.reset();
        m_sharedFinalUbo.reset();
        m_boundSharedL0Tex = nullptr;
        m_usedSharedLastFrame = false;
        sharedKawaseCache().pruneExpired();
        releaseLocalPyramid();
        m_finalUpPipeline.reset();
        m_finalRpFormat.clear();
        m_finalSampleCount = 0;
        m_dummySrb.reset();
        m_dummyUbo.reset();
        m_dummyTex.reset();
        m_sampler.reset();
        m_hasValidFrame = false;
        m_paramsDirty = true;
        m_canRender = false;
        m_finalSrb = nullptr;
    }

    bool ensureCoreResources() {
        if (!m_rhi) {
            return false;
        }
        if (!m_sampler) {
            m_sampler.reset(m_rhi->newSampler(
                QRhiSampler::Linear,
                QRhiSampler::Linear,
                QRhiSampler::None,
                QRhiSampler::ClampToEdge,
                QRhiSampler::ClampToEdge
            ));
            if (!m_sampler->create()) {
                m_sampler.reset();
                return false;
            }
        }
        if (!m_vertShader.isValid()) {
            m_vertShader = loadQsbShader(QStringLiteral(":/shaders/kawase_quad.vert.qsb"));
            m_downFrag = loadQsbShader(QStringLiteral(":/shaders/kawase_down.frag.qsb"));
            m_upFrag = loadQsbShader(QStringLiteral(":/shaders/kawase_up.frag.qsb"));
        }
        if (!m_vertShader.isValid() || !m_downFrag.isValid() || !m_upFrag.isValid()) {
            return false;
        }
        if (!m_dummyUbo) {
            m_dummyUbo.reset(m_rhi->newBuffer(
                QRhiBuffer::Dynamic,
                QRhiBuffer::UniformBuffer,
                sizeof(KawaseUniformBlock)
            ));
            if (!m_dummyUbo->create()) {
                m_dummyUbo.reset();
                return false;
            }
        }
        if (!m_dummyTex) {
            m_dummyTex.reset(m_rhi->newTexture(QRhiTexture::RGBA8, QSize(1, 1), 1, QRhiTexture::RenderTarget));
            if (!m_dummyTex->create()) {
                m_dummyTex.reset();
                return false;
            }
        }
        if (!m_dummySrb) {
            m_dummySrb.reset(m_rhi->newShaderResourceBindings());
            m_dummySrb->setBindings({
                QRhiShaderResourceBinding::uniformBuffer(
                    0,
                    QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                    m_dummyUbo.get()
                ),
                QRhiShaderResourceBinding::sampledTexture(
                    1,
                    QRhiShaderResourceBinding::FragmentStage,
                    m_dummyTex.get(),
                    m_sampler.get()
                ),
            });
            if (!m_dummySrb->create()) {
                m_dummySrb.reset();
                return false;
            }
        }
        return true;
    }

    void ensureFinalPipeline(QRhiRenderTarget *rt) {
        if (!m_rhi || !rt || !rt->renderPassDescriptor()) {
            return;
        }
        const QVector<quint32> fmt = rt->renderPassDescriptor()->serializedFormat();
        const int samples = rt->sampleCount();
        if (m_finalUpPipeline && m_finalRpFormat == fmt && m_finalSampleCount == samples) {
            return;
        }
        m_finalUpPipeline.reset(m_rhi->newGraphicsPipeline());
        m_finalUpPipeline->setShaderStages({
            {QRhiShaderStage::Vertex, m_vertShader},
            {QRhiShaderStage::Fragment, m_upFrag},
        });
        m_finalUpPipeline->setVertexInputLayout(QRhiVertexInputLayout());
        m_finalUpPipeline->setShaderResourceBindings(m_dummySrb.get());
        m_finalUpPipeline->setRenderPassDescriptor(rt->renderPassDescriptor());
        m_finalUpPipeline->setSampleCount(samples);
        m_finalUpPipeline->setFlags(QRhiGraphicsPipeline::UsesScissor);
        QRhiGraphicsPipeline::TargetBlend blend;
        blend.enable = true;
        blend.srcColor = QRhiGraphicsPipeline::One;
        blend.dstColor = QRhiGraphicsPipeline::OneMinusSrcAlpha;
        blend.srcAlpha = QRhiGraphicsPipeline::One;
        blend.dstAlpha = QRhiGraphicsPipeline::OneMinusSrcAlpha;
        m_finalUpPipeline->setTargetBlends({blend});
        if (!m_finalUpPipeline->create()) {
            m_finalUpPipeline.reset();
            return;
        }
        m_finalRpFormat = fmt;
        m_finalSampleCount = samples;
    }

    void ensurePyramid(const QSize &baseSize) {
        if (!m_rhi || baseSize.isEmpty()) {
            return;
        }
        if (m_pyramidBaseSize == baseSize && m_activeLevels > 0 && m_downPipeline && m_upPipeline) {
            return;
        }
        releaseLocalPyramid();
        m_pyramidBaseSize = baseSize;
        m_boundSrcTex = nullptr;

        QSize sz(std::max(1, baseSize.width() / 2), std::max(1, baseSize.height() / 2));
        m_activeLevels = kMaxLevels;
        for (int i = 0; i < m_activeLevels; ++i) {
            m_levelSizes[i] = sz;
            m_levelTex[i].reset(m_rhi->newTexture(QRhiTexture::RGBA8, sz, 1, QRhiTexture::RenderTarget));
            if (!m_levelTex[i]->create()) {
                releaseLocalPyramid();
                return;
            }
            QRhiTextureRenderTargetDescription rtDesc(QRhiColorAttachment(m_levelTex[i].get()));
            m_levelRt[i].reset(m_rhi->newTextureRenderTarget(rtDesc));
            m_levelRp[i].reset(m_levelRt[i]->newCompatibleRenderPassDescriptor());
            if (!m_levelRp[i]) {
                releaseLocalPyramid();
                return;
            }
            m_levelRt[i]->setRenderPassDescriptor(m_levelRp[i].get());
            if (!m_levelRt[i]->create()) {
                releaseLocalPyramid();
                return;
            }

            m_downUbo[i].reset(m_rhi->newBuffer(
                QRhiBuffer::Dynamic,
                QRhiBuffer::UniformBuffer,
                sizeof(KawaseUniformBlock)
            ));
            if (!m_downUbo[i]->create()) {
                releaseLocalPyramid();
                return;
            }

            m_upUbo[i].reset(m_rhi->newBuffer(
                QRhiBuffer::Dynamic,
                QRhiBuffer::UniformBuffer,
                sizeof(KawaseUniformBlock)
            ));
            if (!m_upUbo[i]->create()) {
                releaseLocalPyramid();
                return;
            }

            sz = QSize(std::max(1, sz.width() / 2), std::max(1, sz.height() / 2));
        }

        for (int i = 1; i < m_activeLevels; ++i) {
            m_downSrb[i].reset(m_rhi->newShaderResourceBindings());
            m_downSrb[i]->setBindings({
                QRhiShaderResourceBinding::uniformBuffer(
                    0,
                    QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                    m_downUbo[i].get()
                ),
                QRhiShaderResourceBinding::sampledTexture(
                    1,
                    QRhiShaderResourceBinding::FragmentStage,
                    m_levelTex[i - 1].get(),
                    m_sampler.get()
                ),
            });
            if (!m_downSrb[i]->create()) {
                releaseLocalPyramid();
                return;
            }
        }
        for (int i = 0; i < m_activeLevels; ++i) {
            m_upSrb[i].reset(m_rhi->newShaderResourceBindings());
            m_upSrb[i]->setBindings({
                QRhiShaderResourceBinding::uniformBuffer(
                    0,
                    QRhiShaderResourceBinding::VertexStage | QRhiShaderResourceBinding::FragmentStage,
                    m_upUbo[i].get()
                ),
                QRhiShaderResourceBinding::sampledTexture(
                    1,
                    QRhiShaderResourceBinding::FragmentStage,
                    m_levelTex[i].get(),
                    m_sampler.get()
                ),
            });
            if (!m_upSrb[i]->create()) {
                releaseLocalPyramid();
                return;
            }
        }

        m_downPipeline.reset(m_rhi->newGraphicsPipeline());
        m_downPipeline->setShaderStages({
            {QRhiShaderStage::Vertex, m_vertShader},
            {QRhiShaderStage::Fragment, m_downFrag},
        });
        m_downPipeline->setVertexInputLayout(QRhiVertexInputLayout());
        m_downPipeline->setShaderResourceBindings(m_dummySrb.get());
        m_downPipeline->setRenderPassDescriptor(m_levelRp[0].get());
        if (!m_downPipeline->create()) {
            releaseLocalPyramid();
            return;
        }

        m_upPipeline.reset(m_rhi->newGraphicsPipeline());
        m_upPipeline->setShaderStages({
            {QRhiShaderStage::Vertex, m_vertShader},
            {QRhiShaderStage::Fragment, m_upFrag},
        });
        m_upPipeline->setVertexInputLayout(QRhiVertexInputLayout());
        m_upPipeline->setShaderResourceBindings(m_dummySrb.get());
        m_upPipeline->setRenderPassDescriptor(m_levelRp[0].get());
        if (!m_upPipeline->create()) {
            releaseLocalPyramid();
            return;
        }
    }

    QPointer<QQuickWindow> m_window;
    QRhi *m_rhi = nullptr;
    std::unique_ptr<QRhiSampler> m_sampler;
    QShader m_vertShader;
    QShader m_downFrag;
    QShader m_upFrag;

    std::unique_ptr<QRhiBuffer> m_dummyUbo;
    std::unique_ptr<QRhiTexture> m_dummyTex;
    std::unique_ptr<QRhiShaderResourceBindings> m_dummySrb;
    std::unique_ptr<QRhiGraphicsPipeline> m_downPipeline;
    std::unique_ptr<QRhiGraphicsPipeline> m_upPipeline;
    std::unique_ptr<QRhiGraphicsPipeline> m_finalUpPipeline;
    QVector<quint32> m_finalRpFormat;
    int m_finalSampleCount = 0;

    QSize m_pyramidBaseSize;
    QSize m_lastOutSize;
    QSize m_rtPixelSize;
    QRhiViewport m_finalViewport;
    QRhiShaderResourceBindings *m_finalSrb = nullptr;
    bool m_canRender = false;
    int m_activeLevels = 0;
    std::array<QSize, kMaxLevels> m_levelSizes{};
    std::array<std::unique_ptr<QRhiTexture>, kMaxLevels> m_levelTex;
    std::array<std::unique_ptr<QRhiTextureRenderTarget>, kMaxLevels> m_levelRt;
    std::array<std::unique_ptr<QRhiRenderPassDescriptor>, kMaxLevels> m_levelRp;
    std::array<std::unique_ptr<QRhiBuffer>, kMaxLevels> m_downUbo;
    std::array<std::unique_ptr<QRhiBuffer>, kMaxLevels> m_upUbo;
    std::array<std::unique_ptr<QRhiShaderResourceBindings>, kMaxLevels> m_downSrb;
    std::array<std::unique_ptr<QRhiShaderResourceBindings>, kMaxLevels> m_upSrb;

    QPointer<QSGTextureProvider> m_connectedProvider;
    QMetaObject::Connection m_providerConn;
    QMetaObject::Connection m_providerDestroyedConn;
    std::shared_ptr<std::atomic<bool>> m_armed;
    QRhiTexture *m_srcRhiTex = nullptr;
    QRhiTexture *m_boundSrcTex = nullptr;
    QSize m_srcTexSize;
    uint64_t m_lastRenderedGen = 0;
    float m_uvU0 = 0.0f;
    float m_uvV0 = 0.0f;
    float m_uvUw = 1.0f;
    float m_uvVh = 1.0f;
    bool m_hasValidFrame = false;
    bool m_paramsDirty = true;
    bool m_usedSharedLastFrame = false;

    SharedKawaseKey m_sharedKey;
    std::shared_ptr<SharedKawasePyramid> m_sharedPyramid;
    std::unique_ptr<QRhiBuffer> m_sharedFinalUbo;
    std::unique_ptr<QRhiShaderResourceBindings> m_sharedFinalSrb;
    QRhiTexture *m_boundSharedL0Tex = nullptr;

    double m_dpr = 1.0;
    double m_blurStrength = 0.90;
    double m_saturation = 1.85;
    int m_iterations = 4;
    double m_cornerRadius = 0.0;
    double m_itemWidth = 1.0;
    double m_itemHeight = 1.0;
};

}

DualKawaseRhiBackdrop::DualKawaseRhiBackdrop(QQuickItem *parent)
    : QQuickItem(parent) {
    setFlag(ItemHasContents, true);
}

DualKawaseRhiBackdrop::~DualKawaseRhiBackdrop() {
    if (m_syncConn) {
        QObject::disconnect(m_syncConn);
    }
}

void DualKawaseRhiBackdrop::itemChange(ItemChange change, const ItemChangeData &value) {
    QQuickItem::itemChange(change, value);
    if (change == ItemSceneChange) {
        if (m_syncConn) {
            QObject::disconnect(m_syncConn);
        }
        if (QQuickWindow *win = value.window) {
            m_syncConn = QObject::connect(
                win,
                &QQuickWindow::afterAnimating,
                this,
                [this]() {
                    if (isVisible() && m_textureSource && m_textureSource->isVisible()) {
                        if (m_armed->exchange(false, std::memory_order_acq_rel)) {
                            update();
                        }
                    }
                },
                Qt::DirectConnection
            );
        }
    } else if (change == ItemVisibleHasChanged && value.boolValue) {
        m_armed->store(true, std::memory_order_release);
        update();
    }
}

QSGNode *DualKawaseRhiBackdrop::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *) {
    if (!isVisible() || width() <= 0.0 || height() <= 0.0 || !m_textureSource || !window()) {
        delete oldNode;
        return nullptr;
    }
    auto *node = static_cast<DualKawaseRenderNode *>(oldNode);
    if (!node) {
        node = new DualKawaseRenderNode(m_armed);
    }
    node->sync(this);
    node->markDirty(QSGNode::DirtyForceUpdate);
    return node;
}

void DualKawaseRhiBackdrop::setTextureSource(QQuickItem *src) {
    if (m_textureSource == src) {
        return;
    }
    m_textureSource = src;
    m_armed->store(true, std::memory_order_release);
    emit textureSourceChanged();
    update();
}

void DualKawaseRhiBackdrop::setBlurStrength(double v) {
    if (qFuzzyCompare(m_blurStrength, v)) {
        return;
    }
    m_blurStrength = v;
    m_armed->store(true, std::memory_order_release);
    emit paramsChanged();
    update();
}

void DualKawaseRhiBackdrop::setSaturation(double v) {
    if (qFuzzyCompare(m_saturation, v)) {
        return;
    }
    m_saturation = v;
    m_armed->store(true, std::memory_order_release);
    emit paramsChanged();
    update();
}

void DualKawaseRhiBackdrop::setIterations(int v) {
    v = std::clamp(v, 1, 4);
    if (m_iterations == v) {
        return;
    }
    m_iterations = v;
    m_armed->store(true, std::memory_order_release);
    emit paramsChanged();
    update();
}

void DualKawaseRhiBackdrop::setCornerRadius(double v) {
    v = std::max(0.0, v);
    if (qFuzzyCompare(m_cornerRadius, v)) {
        return;
    }
    m_cornerRadius = v;
    m_armed->store(true, std::memory_order_release);
    emit paramsChanged();
    update();
}

void DualKawaseRhiBackdrop::setSourceRect(const QRectF &r) {
    if (m_sourceRect == r) {
        return;
    }
    m_sourceRect = r;
    m_armed->store(true, std::memory_order_release);
    emit paramsChanged();
    update();
}

extern "C" void youly_register_rhi_qml_types() {
    qmlRegisterType<YouLyRhiBkg>("com.amuseic.rhi", 1, 0, "YouLyRhiBkg");
    qmlRegisterType<RoundedArtworkItem>("com.amuseic.rhi", 1, 0, "RoundedArtworkItem");
    qmlRegisterType<DualKawaseRhiBackdrop>("com.amuseic.rhi", 1, 0, "DualKawaseRhiBackdrop");
    qmlRegisterType<CastTvEncoder>("com.amuseic.rhi", 1, 0, "CastTvEncoder");
}

class ThemeQmlUrlInterceptor : public QQmlAbstractUrlInterceptor {
public:
    void setOverrides(const QString &compiledRoot, const QStringList &relPaths) {
        std::lock_guard<std::mutex> lock(m_mutex);
        m_overrides.clear();
        m_compiledRootPrefix.clear();
        if (compiledRoot.isEmpty() || relPaths.isEmpty()) {
            return;
        }
        QString rootClean = QDir::cleanPath(compiledRoot);
        if (!rootClean.endsWith(QLatin1Char('/'))) {
            rootClean.append(QLatin1Char('/'));
        }
        m_compiledRootPrefix = rootClean;
        for (const QString &raw : relPaths) {
            const QString rel = raw.trimmed();
            if (rel.isEmpty() || rel == QLatin1String("Main.qml") || rel == QLatin1String("singletons/Theme.qml")) {
                continue;
            }
            m_overrides.insert(rel, QUrl::fromLocalFile(rootClean + rel));
        }
    }

    QUrl intercept(const QUrl &path, DataType type) override {
        if (type != DataType::QmlFile && type != DataType::JavaScriptFile && type != DataType::QmldirFile) {
            return path;
        }
        std::lock_guard<std::mutex> lock(m_mutex);
        if (m_overrides.isEmpty()) {
            return path;
        }
        static const QString kQrcPrefix = QStringLiteral("/qt/qml/com/amuseic/app/qml/");
        if (path.scheme() == QLatin1String("qrc")) {
            const QString p = path.path();
            if (p.startsWith(kQrcPrefix)) {
                const QString rel = p.mid(kQrcPrefix.size());
                const auto it = m_overrides.constFind(rel);
                if (it != m_overrides.constEnd()) {
                    return it.value();
                }
            }
            return path;
        }
        if (path.isLocalFile() && !m_compiledRootPrefix.isEmpty()) {
            const QString local = QDir::cleanPath(path.toLocalFile());
            if (local.startsWith(m_compiledRootPrefix)) {
                const QString rel = local.mid(m_compiledRootPrefix.size());
                if (m_overrides.contains(rel)) {
                    return path;
                }
                return QUrl(QStringLiteral("qrc:/qt/qml/com/amuseic/app/qml/") + rel);
            }
        }
        return path;
    }

    QList<QUrl> overrideQrcUrls() {
        std::lock_guard<std::mutex> lock(m_mutex);
        QList<QUrl> urls;
        urls.reserve(m_overrides.size());
        for (auto it = m_overrides.constBegin(); it != m_overrides.constEnd(); ++it) {
            if (it.key().endsWith(QLatin1String(".qml"), Qt::CaseInsensitive)) {
                urls.append(QUrl(QStringLiteral("qrc:/qt/qml/com/amuseic/app/qml/") + it.key()));
            }
        }
        return urls;
    }

private:
    std::mutex m_mutex;
    QString m_compiledRootPrefix;
    QHash<QString, QUrl> m_overrides;
};

static QPointer<QQmlApplicationEngine> g_amuseicQmlEngine;
static ThemeQmlUrlInterceptor g_themeQmlUrlInterceptor;

extern "C" void amuseic_set_theme_qml_overrides(const char *compiled_root_utf8, const char *rel_paths_newline_utf8) {
    const QString root = (compiled_root_utf8 && *compiled_root_utf8)
        ? QString::fromUtf8(compiled_root_utf8)
        : QString();
    QStringList rels;
    if (rel_paths_newline_utf8 && *rel_paths_newline_utf8) {
        rels = QString::fromUtf8(rel_paths_newline_utf8).split(QLatin1Char('\n'), Qt::SkipEmptyParts);
    }
    g_themeQmlUrlInterceptor.setOverrides(root, rels);
}

extern "C" int amuseic_validate_theme_qml_overrides() {
    if (!g_amuseicQmlEngine || QThread::currentThread() != g_amuseicQmlEngine->thread()) {
        return 1;
    }
    const QList<QUrl> urls = g_themeQmlUrlInterceptor.overrideQrcUrls();
    for (const QUrl &url : urls) {
        QQmlComponent comp(g_amuseicQmlEngine.data(), url, QQmlComponent::PreferSynchronous);
        if (comp.isError()) {
            qWarning("[amuseic-theme] QML override validation failed for %s: %s",
                     qPrintable(url.toString()),
                     qPrintable(comp.errorString()));
            return 0;
        }
    }
    return 1;
}

extern "C" void amuseic_ensure_quick_controls_style() {
    // Rust's std::env::set_var on Windows only updates Win32 env, not MSVC CRT
    // _dupenv_s used by Qt's qgetenv; qputenv updates both before QGuiApplication.
    if (qEnvironmentVariableIsEmpty("QT_QUICK_CONTROLS_STYLE")) {
        qputenv("QT_QUICK_CONTROLS_STYLE", "Basic");
    }
}

extern "C" void amuseic_apply_early_application_icon() {
#ifdef __APPLE__
    // When launched from an .app bundle, let macOS use the native bundle icon
    // (AppIcon.icns / Assets.car CFBundleIconName) instead of overriding it via
    // [NSApp setApplicationIconImage:]. Only apply a fallback icon for bare
    // dev binaries (e.g. `cargo run`).
    if (QCoreApplication::applicationFilePath().contains(QLatin1String(".app/Contents/MacOS/"))) {
        return;
    }
    QIcon appIcon(QStringLiteral(":/icons/app-icon.png"));
    if (appIcon.isNull()) {
        appIcon = QIcon(QStringLiteral(":/icons/app-icon.ico"));
    }
#elif defined(_WIN32)
    QIcon appIcon(QStringLiteral(":/icons/app-icon.ico"));
    if (appIcon.isNull()) {
        appIcon = QIcon(QStringLiteral(":/icons/app-icon.png"));
    }
#else
    QIcon appIcon(QStringLiteral(":/icons/app-icon.png"));
    if (appIcon.isNull()) {
        appIcon = QIcon(QStringLiteral(":/icons/app-icon.ico"));
    }
#endif
    if (!appIcon.isNull()) {
        QGuiApplication::setWindowIcon(appIcon);
    }
}

namespace {
std::mutex &startupQtLogMutex() {
    static std::mutex m;
    return m;
}
bool &startupQtLogActive() {
    static bool active = false;
    return active;
}
QByteArray &startupQtLogBuffer() {
    static QByteArray buf;
    return buf;
}
QtMessageHandler &prevQtMessageHandler() {
    static QtMessageHandler prev = nullptr;
    return prev;
}

void startupQtMessageHandler(QtMsgType type, const QMessageLogContext &context, const QString &msg) {
    if (type == QtWarningMsg || type == QtCriticalMsg || type == QtFatalMsg) {
        std::lock_guard<std::mutex> lock(startupQtLogMutex());
        if (startupQtLogActive() && startupQtLogBuffer().size() < 8192) {
            startupQtLogBuffer().append(msg.toUtf8());
            startupQtLogBuffer().append('\n');
        }
    }
    if (auto prev = prevQtMessageHandler()) {
        prev(type, context, msg);
    }
}
} // namespace

extern "C" void amuseic_begin_startup_qt_log_capture() {
    std::lock_guard<std::mutex> lock(startupQtLogMutex());
    startupQtLogBuffer().clear();
    startupQtLogActive() = true;
    static std::once_flag once;
    std::call_once(once, []() {
        prevQtMessageHandler() = qInstallMessageHandler(startupQtMessageHandler);
    });
}

extern "C" void amuseic_end_startup_qt_log_capture(char **out_buf, size_t *out_len) {
    QByteArray captured;
    {
        std::lock_guard<std::mutex> lock(startupQtLogMutex());
        startupQtLogActive() = false;
        captured = std::move(startupQtLogBuffer());
        startupQtLogBuffer().clear();
    }
    if (!out_buf || !out_len) {
        return;
    }
    *out_buf = nullptr;
    *out_len = 0;
    if (captured.isEmpty()) {
        return;
    }
    char *buf = static_cast<char *>(std::malloc(static_cast<size_t>(captured.size()) + 1));
    if (!buf) {
        return;
    }
    std::memcpy(buf, captured.constData(), static_cast<size_t>(captured.size()));
    buf[captured.size()] = '\0';
    *out_buf = buf;
    *out_len = static_cast<size_t>(captured.size());
}

extern "C" int amuseic_qml_has_root_objects() {
    return (g_amuseicQmlEngine && !g_amuseicQmlEngine->rootObjects().isEmpty()) ? 1 : 0;
}

extern "C" int amuseic_read_qrc_qml(const char *rel_path_utf8, char **out_buf, size_t *out_len) {
    if (!rel_path_utf8 || !*rel_path_utf8 || !out_buf || !out_len) {
        return 0;
    }
    *out_buf = nullptr;
    *out_len = 0;
    const QString qrcPath = QStringLiteral(":/qt/qml/com/amuseic/app/qml/") + QString::fromUtf8(rel_path_utf8);
    QFile f(qrcPath);
    if (!f.open(QIODevice::ReadOnly)) {
        return 0;
    }
    const QByteArray bytes = f.readAll();
    char *buf = static_cast<char *>(std::malloc(static_cast<size_t>(bytes.size()) + 1));
    if (!buf) {
        return 0;
    }
    if (!bytes.isEmpty()) {
        std::memcpy(buf, bytes.constData(), static_cast<size_t>(bytes.size()));
    }
    buf[bytes.size()] = '\0';
    *out_buf = buf;
    *out_len = static_cast<size_t>(bytes.size());
    return 1;
}

extern "C" void amuseic_free_buffer(char *buf) {
    std::free(buf);
}

extern "C" void amuseic_install_image_disk_cache(void *qml_engine) {
    if (auto *engine = static_cast<QQmlApplicationEngine *>(qml_engine)) {
        g_amuseicQmlEngine = engine;
        engine->addUrlInterceptor(&g_themeQmlUrlInterceptor);
        engine->setNetworkAccessManagerFactory(new AmuseicNetworkAccessManagerFactory());
    }
    static std::atomic<bool> stateHookInstalled{false};
    if (auto *guiApp = qobject_cast<QGuiApplication *>(QCoreApplication::instance())) {
        bool expected = false;
        if (stateHookInstalled.compare_exchange_strong(expected, true, std::memory_order_acq_rel)) {
            QObject::connect(guiApp, &QGuiApplication::applicationStateChanged, guiApp, [](Qt::ApplicationState state) {
                if (state == Qt::ApplicationHidden || state == Qt::ApplicationSuspended) {
                    artworkMemoryCache().clear();
                }
            });
        }
    }
    artworkDiskCache(false).schedulePrune();
    artworkDiskCache(true).schedulePrune();
}

extern "C" void amuseic_clear_qml_component_cache() {
    if (!g_amuseicQmlEngine) {
        return;
    }
    if (QThread::currentThread() == g_amuseicQmlEngine->thread()) {
        g_amuseicQmlEngine->clearComponentCache();
    } else {
        QMetaObject::invokeMethod(g_amuseicQmlEngine.data(), []() {
            if (g_amuseicQmlEngine) {
                g_amuseicQmlEngine->clearComponentCache();
            }
        }, Qt::QueuedConnection);
    }
}

extern "C" int amuseic_register_font_file(const char *path_utf8) {
    if (!path_utf8 || !*path_utf8) {
        return -1;
    }
    static std::mutex s_fontMutex;
    static QSet<QString> s_loadedFonts;
    const QString path = QString::fromUtf8(path_utf8);
    std::lock_guard<std::mutex> lock(s_fontMutex);
    if (s_loadedFonts.contains(path)) {
        return 0;
    }
    const int id = QFontDatabase::addApplicationFont(path);
    if (id >= 0) {
        s_loadedFonts.insert(path);
    }
    return id;
}

extern "C" void amuseic_clear_image_cache() {
    artworkMemoryCache().clear();
    artworkEncodedCache().clear();
    artworkDiskCache(false).clear();
    artworkDiskCache(true).clear();
    registeredDiskCaches().clearAll();
}
