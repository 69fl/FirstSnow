cbuffer Uniforms : register(b0) {
    float2 u_origin;
    float2 u_size;
    float u_time;
    float u_scale;
    int u_occN;
    int u_pad;
};

struct Label {
    float4 a; // cx, cy, w, h
    float4 b; // u0, v0, u1, v1
    float4 c; // tint rgba
    float4 d; // rot, sky, 0, 0
};

StructuredBuffer<Label> g_labels : register(t0);
StructuredBuffer<float4> g_occ : register(t1);
Texture2D<float4> g_atlas : register(t2);
SamplerState g_sampler : register(s0);

static const float2 quadV[4] = {
    float2(-1.0, -1.0),
    float2( 1.0, -1.0),
    float2(-1.0,  1.0),
    float2( 1.0,  1.0)
};

float2 toNDC(float2 p) {
    float2 q = (p - u_origin) / u_size;
    return float2(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0);
}

bool occluded(float2 p) {
    for (int j = 0; j < u_occN; j++) {
        float4 r = g_occ[j];
        float2 c = r.xy + r.zw * 0.5;
        float2 q = abs(p - c) - r.zw * 0.5 + 11.0;
        float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - 11.0;
        if (d < 0.0) return true;
    }
    return false;
}

struct LabOut {
    float4 pos : SV_Position;
    float2 uv : TEXCOORD0;
    float2 world : TEXCOORD1;
    nointerpolation float4 tint : TEXCOORD2;
    nointerpolation float sky : TEXCOORD3;
};

LabOut labelV(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    Label l = g_labels[iid];
    float2 t = quadV[vid] * 0.5 + 0.5;
    float2 off = (t - 0.5) * l.a.zw;
    float r = l.d.x;
    float2 ro = float2(off.x * cos(r) - off.y * sin(r), off.x * sin(r) + off.y * cos(r));
    LabOut o;
    o.world = l.a.xy + ro;
    o.pos = float4(toNDC(o.world), 0.0, 1.0);
    o.uv = lerp(l.b.xy, l.b.zw, t);
    o.tint = l.c;
    o.sky = l.d.y;
    return o;
}

float4 labelF(LabOut inp) : SV_Target {
    if (inp.sky > 0.5 && occluded(inp.world)) discard;
    float a = g_atlas.Sample(g_sampler, inp.uv).a;
    return float4(inp.tint.rgb * a, a) * inp.tint.a;
}
