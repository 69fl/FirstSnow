cbuffer Uniforms : register(b0) {
    float2 u_origin;
    float2 u_size;
    float u_time;
    float u_scale;
    int u_occN;
    int u_pad;
};

cbuffer FW : register(b1) {
    float fw_now;
    float fw_wind;
    float2 fw_pad;
};

struct Star {
    float4 a; // p0.xy, v0.xy
    float4 b; // t0, life, k, g
    float4 c; // rgb, brightness
    float4 d; // rgb after change, change at (0..1)
    float4 e; // tail seconds, glitter, strobe Hz, flags+seed
};

StructuredBuffer<Star> g_stars : register(t0);
StructuredBuffer<float4> g_occ : register(t1);

static const float2 quadV[4] = {
    float2(-1.0, -1.0),
    float2( 1.0, -1.0),
    float2(-1.0,  1.0),
    float2( 1.0,  1.0)
};

static const int SEG = 8;

float2 toNDC(float2 p) {
    float2 q = (p - u_origin) / u_size;
    return float2(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0);
}

float hash21(float2 p) {
    p = frac(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return frac(p.x * p.y);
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

float2 starAt(float2 p0, float2 v0, float k, float2 G, float t) {
    float kk = max(k, 1e-4);
    float e = exp(-kk * t);
    return p0 + G / kk * t + (v0 - G / kk) * (1.0 - e) / kk;
}

struct StarOut {
    float4 pos : SV_Position;
    float2 local : TEXCOORD0;
    float2 world : TEXCOORD1;
    nointerpolation float4 m0 : TEXCOORD2; // hl, r, tA, tB
    nointerpolation float4 m1 : TEXCOORD3; // seed, grainy, hand, bloom
    nointerpolation float4 m2 : TEXCOORD4; // col.rgb, inten
};

StarOut starV(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    Star s = g_stars[iid / SEG];
    int seg = int(iid % SEG);
    StarOut o = (StarOut)0;
    float age = fw_now - s.b.x;
    float life = s.b.y;
    if (age < 0.0 || age > life) {
        o.pos = float4(-9.0, -9.0, 0.0, 1.0);
        return o;
    }
    float tail = s.e.x;
    float ta = max(age - tail * float(seg) / float(SEG), 0.0);
    float tb = max(age - tail * float(seg + 1) / float(SEG), 0.0);
    if (seg > 0 && ta <= 0.0) {
        o.pos = float4(-9.0, -9.0, 0.0, 1.0);
        return o;
    }
    float2 G = float2(fw_wind, s.b.w);
    float2 A = starAt(s.a.xy, s.a.zw, s.b.z, G, ta);
    float2 B = starAt(s.a.xy, s.a.zw, s.b.z, G, tb);
    float f = float(seg) / float(SEG);
    float flags = floor(s.e.w);
    float fl = fmod(flags, 16.0);
    float wide = fmod(fl, 8.0) > 3.5 ? 1.9 : (fl > 7.5 ? 1.45 : (fmod(flags, 32.0) > 15.5 ? 0.55 : 1.0));
    float hand = flags > 31.5 ? 1.0 : 0.0;
    float r = (0.85 + 0.55 * (1.0 - age / max(life, 0.001))) * (1.0 - 0.55 * f) * wide;
    bool cool0 = fmod(flags, 4.0) > 1.5;
    float bloom = (seg == 0 && hand < 0.5 && !cool0) ? smoothstep(0.1, 0.5, age) : 0.0;
    float R = r * (bloom > 0.5 ? 11.0 : 5.0);
    float2 axis = A - B;
    float len = length(axis);
    float2 dir = len > 1e-3 ? axis / len : float2(1.0, 0.0);
    float2 nrm = float2(-dir.y, dir.x);
    float hl = len * 0.5;
    float2 q = quadV[vid];
    float2 local = float2(q.x * (hl + R), q.y * R);
    float2 c = (A + B) * 0.5;
    o.world = c + dir * local.x + nrm * local.y;
    o.pos = float4(toNDC(o.world), 0.0, 1.0);
    o.local = local;

    float x = age / max(life, 0.001);
    float3 col = lerp(s.c.rgb, s.d.rgb, smoothstep(s.d.w - 0.04, s.d.w + 0.04, x));
    if (!cool0) col = lerp(lerp(col, float3(1.0, 0.97, 0.9), 0.6), col, smoothstep(0.0, 0.07, age));
    col = lerp(col, col * float3(1.0, 0.55, 0.3), smoothstep(0.7, 1.0, x));
    float seed = s.e.w - flags;
    col = lerp(col, float3(1.0, 0.5, 0.18), f * 0.7);
    float inten = s.c.a * pow(max(1.0 - f, 0.0), 1.3) * (1.0 - smoothstep(0.78, 1.0, x));
    if (s.e.y > 0.0) {
        float g = hash21(float2(seed * 91.0 + float(seg), floor(fw_now * 26.0)));
        inten *= lerp(1.0, 0.25 + 1.6 * step(0.62, g), s.e.y * smoothstep(0.1, 0.4, x));
    }
    if (s.e.z > 0.0) inten *= step(0.45, frac(fw_now * s.e.z + seed * 3.0)) * 1.3;
    if (x > 0.82) inten *= 0.6 + 0.8 * step(0.5, hash21(float2(seed * 13.0, floor(fw_now * 18.0))));
    float grainy = seg == 0 ? s.e.y * 0.5 : saturate(0.55 + s.e.y);
    o.m0 = float4(hl, r, s.b.x + ta, s.b.x + tb);
    o.m1 = float4(seed, grainy, hand, bloom);
    o.m2 = float4(col, inten);
    return o;
}

float4 starF(StarOut inp) : SV_Target {
    if (inp.m1.z < 0.5 && occluded(inp.world)) discard;
    float hl = inp.m0.x;
    float r = max(inp.m0.y, 0.05);
    float tA = inp.m0.z;
    float tB = inp.m0.w;
    float seed = inp.m1.x;
    float grainy = inp.m1.y;
    float bloom_f = inp.m1.w;
    float3 col = inp.m2.rgb;
    float inten = inp.m2.w;

    float2 p = inp.local;
    float d = length(float2(max(abs(p.x) - hl, 0.0), p.y));
    float along = saturate((p.x + hl) / max(2.0 * hl, 1e-3));
    float shed = tA - (1.0 - along) * (tA - tB);
    float grain = hash21(float2(seed * 97.0, floor(shed * 90.0)));
    float tw = hash21(float2(grain * 31.0, floor(u_time * 24.0)));
    float sparkle = lerp(1.0, (0.2 + 1.8 * step(0.55, grain)) * (0.6 + 0.8 * tw), grainy);
    float core = exp(-(d * d) / (r * r) * 1.6);
    float halo = exp(-(d * d) / (r * r * 5.0)) * 0.28;
    float bloom = exp(-(d * d) / (r * r * 26.0)) * 0.09 * bloom_f;
    float e = inten * sparkle;
    float3 hot = col * e * (core * 1.7 + halo + bloom);
    float3 rgb = 1.0 - exp(-hot * 1.5);
    float m = max(rgb.r, max(rgb.g, rgb.b));
    float a = saturate(max(core * e * 0.65, m));
    return float4(rgb, a);
}
