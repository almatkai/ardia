package com.ardia.android.glass

internal const val GLASS_AGSL = """
uniform shader content;
uniform float4 box;
uniform float corner;
uniform float bezel;
uniform float refraction;
uniform float chroma;
uniform float lightAngle;
uniform float highlight;
uniform float saturation;
uniform float4 tint;
uniform float2 glowPos;
uniform float glowStrength;
uniform float glowRadius;

float sdf(float2 p) {
    float2 c = (box.xy + box.zw) * 0.5;
    float2 b = (box.zw - box.xy) * 0.5;
    float2 q = abs(p - c) - b + corner;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - corner;
}

float3 shade(float3 col) {
    float lum = dot(col, float3(0.2126, 0.7152, 0.0722));
    col = mix(float3(lum), col, saturation);
    return mix(col, tint.rgb, tint.a);
}

float3 glow(float3 col, float2 coord) {
    if (glowStrength <= 0.001) { return col; }
    float2 g = coord - glowPos;
    return col + glowStrength * 0.22 * exp(-dot(g, g) / (glowRadius * glowRadius));
}

half4 main(float2 coord) {
    float d = sdf(coord);
    if (d > 1.0) { return half4(0.0); }
    float t = clamp(-d / max(bezel, 1.0), 0.0, 1.0);
    if (t >= 1.0) {
        return half4(half3(clamp(glow(shade(content.eval(coord).rgb), coord), 0.0, 1.0)), 1.0);
    }
    float2 grad = float2(sdf(coord + float2(1.0, 0.0)) - d, sdf(coord + float2(0.0, 1.0)) - d);
    float2 n = grad / max(length(grad), 0.0001);
    float bend = pow(1.0 - t, 2.5);
    float2 offset = -n * bend * refraction;
    float ca = chroma * bend;
    float3 col;
    if (ca <= 0.0005) {
        col = float3(content.eval(coord + offset).rgb);
    } else {
        col.r = content.eval(coord + offset * (1.0 + ca)).r;
        col.g = content.eval(coord + offset).g;
        col.b = content.eval(coord + offset * (1.0 - ca)).b;
    }
    col = shade(col);
    float2 light = float2(cos(lightAngle), sin(lightAngle));
    float spec = pow(abs(dot(n, light)), 5.0);
    float rim = 1.0 - smoothstep(0.0, 2.5, -d);
    col += (rim * (0.2 + 0.8 * spec) + pow(1.0 - t, 4.0) * 0.12 * spec) * highlight;
    col = clamp(glow(col, coord), 0.0, 1.0);
    float alpha = 1.0 - smoothstep(-0.75, 0.75, d);
    return half4(half3(col) * alpha, alpha);
}
"""
