cbuffer Params : register(b0) {
    float2 spread;
    float scale;
    float headroom;
};

Texture2D<float4> frame : register(t0);
SamplerState linearClamp : register(s0);

struct Corner {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

Corner vertex(uint id : SV_VertexID) {
    Corner corner;
    corner.uv = float2((id << 1) & 2, id & 2);
    corner.position = float4(corner.uv * float2(2, -2) + float2(-1, 1), 0, 1);
    return corner;
}

float3 tone(float2 uv) {
    static const float knee = 0.8;
    float3 color = max(frame.SampleLevel(linearClamp, uv, 0).rgb, 0) * scale;
    float peak = max(color.r, max(color.g, color.b));
    if (peak <= knee) return color;
    float top = (headroom - knee) / (1 - knee);
    float over = (min(peak, headroom) - knee) / (1 - knee);
    float mapped = knee + (1 - knee) * over * (1 + over / (top * top)) / (1 + over);
    return color * (mapped / peak);
}

float4 pixel(Corner corner) : SV_Target {
    float2 flip = float2(spread.x, -spread.y);
    float3 color = (tone(corner.uv + spread) + tone(corner.uv - spread) + tone(corner.uv + flip) + tone(corner.uv - flip)) * 0.25;
    float3 low = color * 12.92;
    float3 high = 1.055 * pow(max(color, 0.0031308), 1 / 2.4) - 0.055;
    return float4(saturate(color <= 0.0031308 ? low : high), 1);
}
