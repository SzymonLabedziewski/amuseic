#version 440
layout(location = 0) in vec2 vUv;
layout(location = 1) in vec4 vSweep;
layout(location = 2) in float vAlpha;

layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float brightAlpha;
    float darkAlpha;
};

layout(binding = 1) uniform sampler2D atlas;

void main() {
    vec4 tex = texture(atlas, vUv);
    if (vSweep.w > 0.5) {
        fragColor = tex * (vAlpha * brightAlpha * qt_Opacity);
        return;
    }

    // Fill edge: mostly linear with softened shoulders (80% linear + 20%
    // smoothstep), fitted to a measured reference sweep.
    float fade = max(vSweep.z, 0.001);
    float t = clamp((vSweep.x - vSweep.y) / fade, 0.0, 1.0);
    float p = mix(t, t * t * (3.0 - 2.0 * t), 0.2);
    float maskAlpha = mix(brightAlpha, darkAlpha, p);
    fragColor = tex * (maskAlpha * vAlpha * qt_Opacity);
}
