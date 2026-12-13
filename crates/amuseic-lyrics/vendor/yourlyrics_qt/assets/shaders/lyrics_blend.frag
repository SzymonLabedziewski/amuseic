#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 maskStops;   // x: topSolid, y: midBottom, z: controlsFade, w: fullFadeStart
    float viewHeight; // unpadded LyricsColumn height
    float padY;       // vertical bleed padding (12px)
    float maskOpen;   // 0 = controls visible, 1 = iOS idle full-height lyrics
};

layout(binding = 1) uniform sampler2D source;

void main() {
    float viewY = qt_TexCoord0.y * (viewHeight + padY * 2.0) - padY;
    float topSolid = max(maskStops.x, 1.0);

    float mask = 1.0;
    if (viewY <= 0.0) {
        mask = 0.0;
    } else if (viewY < topSolid) {
        mask = clamp(viewY / topSolid, 0.0, 1.0);
    } else if (viewY <= maskStops.y) {
        mask = 1.0;
    } else if (viewY <= maskStops.z) {
        float span = max(maskStops.z - maskStops.y, 1.0);
        mask = mix(1.0, maskOpen, clamp((viewY - maskStops.y) / span, 0.0, 1.0));
    } else if (viewY <= maskStops.w) {
        mask = maskOpen;
    } else {
        float tail = max(viewHeight - maskStops.w, 1.0);
        mask = maskOpen * clamp((viewHeight - viewY) / tail, 0.0, 1.0);
    }

    vec4 c = texture(source, qt_TexCoord0);
    fragColor = vec4(c.rgb * mask * qt_Opacity, 0.0);
}
