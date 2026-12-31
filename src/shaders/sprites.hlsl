cbuffer Uniforms : register(b0) {
    float2 u_origin;
    float2 u_size;
    float u_time;
    float u_scale;
    int u_occN;
    int u_pad;
};

struct Sprite {
    float4 a;
    float4 b;
    float4 c;
};

StructuredBuffer<Sprite> g_sprites : register(t0);
StructuredBuffer<float4> g_occ : register(t1);
Texture2D<float4> g_moon : register(t2);
Texture2D<float4> g_sky : register(t3);
SamplerState g_sampler : register(s0);

static const float2 quadV[4] = {
    float2(-1.0, -1.0),
    float2( 1.0, -1.0),
    float2(-1.0,  1.0),
    float2( 1.0,  1.0)
};
static const float PI = 3.14159265359;

float2 toNDC(float2 p) {
    float2 q = (p - u_origin) / u_size;
    return float2(q.x * 2.0 - 1.0, 1.0 - q.y * 2.0);
}

float hash21(float2 p) {
    p = frac(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return frac(p.x * p.y);
}

float vnoise(float2 p) {
    float2 i = floor(p);
    float2 f = frac(p);
    float2 w = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + float2(1.0, 0.0));
    float c = hash21(i + float2(0.0, 1.0));
    float d = hash21(i + float2(1.0, 1.0));
    return lerp(lerp(a, b, w.x), lerp(c, d, w.x), w.y);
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

float cover(float d, float aa) { return saturate(0.5 - d / max(aa, 1e-4)); }

float sdSeg(float2 p, float2 a, float2 b, out float h) {
    float2 pa = p - a;
    float2 ba = b - a;
    h = saturate(dot(pa, ba) / max(dot(ba, ba), 1e-5));
    return length(pa - ba * h);
}

float sdBox(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float2 rot2(float2 p, float a) {
    float c = cos(a);
    float s = sin(a);
    return float2(c * p.x - s * p.y, s * p.x + c * p.y);
}

float2 festiveRot(float2 l, float a) {
    return float2(l.x * cos(a) + l.y * sin(a), -l.x * sin(a) + l.y * cos(a));
}

void over(inout float4 acc, float3 col, float a) {
    acc.rgb = col * a + acc.rgb * (1.0 - a);
    acc.a = a + acc.a * (1.0 - a);
}

float3 snowLit(float2 d, float2 texP, float seed, float time) {
    float r2 = dot(d, d);
    float3 n = float3(d.x, d.y, sqrt(max(1.0 - r2, 0.0)));
    float3 L = normalize(float3(-0.55, 0.62, 0.56));
    float ndl = dot(n, L);
    float wrap = saturate((ndl + 0.42) / 1.42);
    float3 col = lerp(float3(0.60, 0.69, 0.87), float3(1.0, 0.996, 0.988), pow(wrap, 0.8));
    float rim = pow(saturate(1.0 - n.z), 2.5);
    col = lerp(col, float3(0.88, 0.93, 1.0), rim * 0.3);
    col += (vnoise(texP * 1.9 + seed * 13.1) - 0.5) * 0.055 + (vnoise(texP * 5.1 + seed * 3.7) - 0.5) * 0.035;
    float hs = hash21(floor(texP * 1.35) + seed);
    float tw = step(0.95, hs) * pow(saturate(sin(time * 2.6 + hs * 70.0)), 10.0) * saturate(ndl + 0.15);
    return col + tw * 0.85;
}

struct SpOut {
    float4 pos : SV_Position;
    float2 local : TEXCOORD0;
    nointerpolation float4 a : TEXCOORD1;
    nointerpolation float4 b : TEXCOORD2;
    nointerpolation float4 c : TEXCOORD3;
};

SpOut festiveV(Sprite s, uint vid) {
    SpOut o;
    o.a = s.a;
    o.b = s.b;
    o.c = s.c;
    int k = int(s.b.x + 0.5);
    float R = s.a.z;
    float2 lo, hi;
    if (k == 11) { lo = float2(-R * 1.9, -2.0); hi = float2(R * 1.9, s.b.w + R * 3.2); }
    else if (k == 12) { lo = float2(-R * 2.6, -R * 2.6); hi = float2(R * 2.6, R * 2.6); }
    else if (k == 13) { lo = float2(-9.0, -3.0); hi = float2(9.0, 12.0 + s.b.z * 3.4); }
    else if (k == 15) { lo = float2(-R * 0.5 - 4.0, -4.0); hi = float2(R * 0.5 + 4.0, s.b.w * s.b.z + 5.0); }
    else if (k == 16) { lo = float2(-R * 3.2, -R * 3.2); hi = float2(R * 3.2, R * 3.2); }
    else if (k == 17) { lo = float2(-R * 1.5, -R * 2.0); hi = float2(R * 1.8, R * 1.1); }
    else if (k == 18) { lo = float2(-R * 1.4, -R * 2.9); hi = float2(R * 1.9, 1.0); }
    else if (k == 19) { lo = float2(-R * 1.3, -R * 1.3); hi = float2(R * 1.3, R * 1.3); }
    else if (k == 20) { lo = float2(-6.0, -8.0) * R; hi = float2(48.0, 22.0) * R; }
    else if (k == 21) { lo = float2(-R * 1.4 - 1.0, -R * 2.0 - 1.0); hi = float2(R * 1.4 + 1.0, R * 1.7 + 1.0); }
    else if (k == 22) { lo = float2(-R * 1.6, -2.0); hi = float2(R * 1.6, s.b.w + R * 4.2); }
    else if (k == 23) { lo = float2(-46.0, -72.0); hi = float2(46.0, 6.0); }
    else if (k == 24) { lo = float2(-R * 1.2 - 1.0, -R * 1.6 - 1.0); hi = float2(R * 1.2 + 1.0, R * 1.4 + 1.0); }
    else if (k == 25) { lo = float2(-19.0, -82.0); hi = float2(25.0, 3.0); }
    else if (k == 26) { lo = float2(-R * 1.25, -R * 2.25); hi = float2(R * 1.25, R * 0.3); }
    else if (k == 27) { lo = float2(-R * 3.1, -R * 2.5); hi = float2(R * 3.1, R * 2.5); }
    else if (k == 28) { lo = -s.c.xy * 0.5; hi = s.c.xy * 0.5; }
    else if (k == 29) { lo = float2(-90.0, -214.0); hi = float2(90.0, 4.0); }
    else if (k == 30) { lo = float2(-8.0, -1.0); hi = float2(8.0, R + 6.0); }
    else { lo = float2(-R * 1.7, -R - 13.0); hi = float2(R * 1.7, R + 4.0); }
    float2 l = lerp(lo, hi, quadV[vid] * 0.5 + 0.5);
    float ang = (k == 11 || k == 12 || k == 14 || k == 15 || k == 17 || k == 19 || k == 20 || k == 22 || k == 23 || k == 24 || k == 25 || k == 27 || k == 28 || k == 29 || k == 30) ? s.b.y : 0.0;
    o.local = l;
    o.pos = float4(toNDC(s.a.xy + festiveRot(l, ang)), 0.0, 1.0);
    return o;
}

float2 festiveWorld(SpOut inp) {
    int k = int(inp.b.x + 0.5);
    float ang = (k == 11 || k == 12 || k == 14 || k == 15 || k == 17 || k == 19 || k == 20 || k == 22 || k == 23 || k == 24 || k == 25 || k == 27 || k == 28 || k == 29 || k == 30) ? inp.b.y : 0.0;
    return inp.a.xy + festiveRot(inp.local, ang);
}

SpOut spriteV(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    Sprite s = g_sprites[iid];
    float k = s.b.x;
    float r = s.a.z;
    SpOut o;
    o.a = s.a;
    o.b = s.b;
    o.c = s.c;
    int ki = int(k + 0.5);
    if (ki >= 11) return festiveV(s, vid);
    if (ki == 10) {
        float2 wp = s.a.xy + (quadV[vid] * 0.5 + 0.5) * s.c.xy;
        o.local = wp;
        o.pos = float4(toNDC(wp), 0.0, 1.0);
        return o;
    }
    if (ki == 7 || ki == 9) {
        float2 p0 = s.a.xy, p1 = s.c.xy;
        float2 dir = normalize(p1 - p0 + float2(1e-4, 0.0));
        float2 nrm = float2(-dir.y, dir.x);
        float w = ki == 9 ? s.a.z * 7.0 + 2.0 : s.a.z + 1.2;
        float2 t = quadV[vid];
        float2 wp = (t.x < 0.0 ? p0 - dir * w : p1 + dir * w) + nrm * t.y * w;
        o.local = wp;
        o.pos = float4(toNDC(wp), 0.0, 1.0);
        return o;
    }
    float2 ext;
    if (k < 0.5) ext = float2(r * 1.45 + 1.0, r * 1.45 + 1.0);
    else if (k < 1.5) ext = float2(r * 1.7 + 1.0, r * 1.7 + 1.0);
    else if (k < 2.5) ext = float2(r + 2.0, r * s.b.w + 2.0);
    else if (k < 3.5) ext = float2(r * 3.2 + 1.0, r * 3.2 + 1.0);
    else if (k < 4.5) ext = float2(r, r * max(s.b.w, 0.05)) * 1.25;
    else if (k < 5.5) ext = float2(r * 1.8 + 2.0, r * 2.4 + 2.0);
    else if (k < 6.5) ext = float2(r * 1.3 + 1.0, r * 1.3 + 1.0);
    else ext = float2(r * 1.25, r * 1.25);
    float2 off = quadV[vid] * ext;
    o.local = off;
    o.pos = float4(toNDC(s.a.xy + off), 0.0, 1.0);
    return o;
}

// ---------------------------------------------------------------- MidAutumn (16..19)
float4 moonF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z;
    float d = length(p) - R;
    float2 q = p / R;
    float r = length(q);
    float halo = exp(-max(r - 1.0, 0.0) * 1.8) * 0.2 + exp(-max(r - 1.0, 0.0) * 8.0) * 0.28;
    float4 acc = float4(float3(1.0, 0.86, 0.62) * halo, halo * 0.55);
    if (d < aa * 2.0) {
        float3 n = float3(q.x, -q.y, sqrt(max(1.0 - dot(q, q), 0.0)));
        n = normalize(float3(n.x * 0.995 + n.z * 0.1, n.y * 0.996 - n.z * 0.09, n.z));
        float lon = atan2(n.x, n.z);
        float lat = asin(clamp(n.y, -1.0, 1.0));
        float2 uv = float2(lon / PI + 0.5, 0.5 - lat / PI);
        uint tw = 0, th = 0;
        g_moon.GetDimensions(tw, th);
        float3 c = tw > 1 ? g_moon.SampleLevel(g_sampler, uv, 0).rgb : float3(0.75, 0.75, 0.75);
        float z = n.z;
        float lum = pow(saturate(dot(c, float3(0.3, 0.59, 0.11))), 1.2) * 1.55;
        lum *= lerp(0.8, 1.0, pow(saturate(z), 0.3));
        lum = 0.22 + 0.86 * lum;
        c = lum * lerp(float3(0.9, 0.88, 0.86), float3(1.03, 0.95, 0.8), smoothstep(0.4, 1.0, lum));
        c = lerp(c, c * float3(1.12, 0.78, 0.5), inp.b.w * 0.85);
        over(acc, saturate(c), cover(d, aa));
    }
    return acc * inp.a.w;
}

float4 rabbitLanternF(SpOut inp, float aa, float time) {
    float2 p = inp.local;
    float R = inp.a.z;
    p.x *= inp.c.x >= 0.0 ? 1.0 : -1.0;
    float flick = 0.93 + 0.07 * sin(time * 9.0 + inp.a.x * 0.1) * sin(time * 5.3);
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float3 hot = float3(1.0, 0.93, 0.74) * flick;
    float3 warm = float3(1.0, 0.66, 0.36);
    float2 bq = p / float2(R * 1.15, R * 0.78);
    float body = (length(bq) - 1.0) * R * 0.78;
    float3 col = lerp(hot, warm, smoothstep(0.1, 1.0, length(bq)));
    col *= 0.93 + 0.07 * cos(p.x / R * 10.0);
    col *= 0.72 + 0.28 * smoothstep(-1.6, -0.4, body);
    over(acc, col, cover(body, aa));
    float2 tc = float2(-R * 1.12, -R * 0.2);
    float tail = length(p - tc) - R * 0.24;
    over(acc, lerp(hot, warm, 0.5) * (0.75 + 0.25 * smoothstep(-0.8, -0.2, tail)), cover(tail, aa));
    float2 hcn = float2(R * 0.98, -R * 0.5);
    for (int e = 0; e < 2; e++) {
        float2 b0 = hcn + (e == 0 ? float2(-R * 0.16, -R * 0.3) : float2(R * 0.1, -R * 0.36));
        float2 b1 = hcn + (e == 0 ? float2(-R * 0.5, -R * 1.32) : float2(R * 0.02, -R * 1.42));
        float hb;
        float ear = sdSeg(p, b0, b1, hb) - R * lerp(0.16, 0.19, sin(hb * 3.14159));
        over(acc, lerp(hot, warm, 0.4 + 0.3 * hb) * (0.74 + 0.26 * smoothstep(-0.9, -0.3, ear)), cover(ear, aa));
        float inner = sdSeg(p, lerp(b0, b1, 0.2), lerp(b0, b1, 0.85), hb) - R * 0.06;
        over(acc, float3(0.95, 0.38, 0.4), cover(inner, aa) * 0.75);
    }
    float head = length((p - hcn) / float2(1.05, 1.0)) - R * 0.5;
    float3 hcol = lerp(hot, warm, smoothstep(0.0, R * 0.55, length(p - hcn - float2(-R * 0.1, R * 0.1))));
    hcol *= 0.72 + 0.28 * smoothstep(-1.4, -0.4, head);
    over(acc, hcol, cover(head, aa));
    over(acc, float3(0.85, 0.08, 0.1), cover(length(p - hcn - float2(R * 0.2, -R * 0.06)) - R * 0.09, aa));
    over(acc, float3(0.95, 0.45, 0.5), cover(length(p - hcn - float2(R * 0.47, R * 0.08)) - R * 0.06, aa));
    float2 fc = float2(-R * 0.15, -R * 0.74);
    float2 fp = p - fc;
    float fa = atan2(fp.y, fp.x);
    float flower = length(fp) - R * (0.2 + 0.07 * cos(fa * 5.0));
    over(acc, float3(0.88, 0.1, 0.12), cover(flower, aa));
    over(acc, float3(1.0, 0.78, 0.3), cover(length(fp) - R * 0.07, aa));
    return acc * inp.a.w;
}

float4 mortarF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z;
    float sq = inp.b.z;
    float H = R * 1.15;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    if (inp.b.w > 0.5) {
        float hb;
        float st = sdSeg(p, float2(R * 0.15, -H + 2.0), float2(R * 1.05, -H - R * 1.55), hb) - lerp(1.15, 0.95, hb);
        float3 w = float3(0.8, 0.62, 0.42) * (0.85 + 0.2 * hb);
        over(acc, w, cover(st, aa));
    }
    float t = saturate(-p.y / H);
    float halfW = R * (1.0 - 0.09 * sin(t * 3.14159)) * lerp(1.0, 1.04, t);
    float body = max(abs(p.x) - halfW, max(p.y, -p.y - H));
    float xn = p.x / halfW;
    float3 wood = float3(0.6, 0.38, 0.22);
    float shade = 0.62 + 0.42 * sqrt(saturate(1.0 - xn * xn)) * (0.85 + 0.15 * saturate(-xn));
    float grain = 0.94 + 0.06 * sin(xn * 9.0 + sin(p.y * 0.35) * 0.8);
    float3 col = wood * shade * grain;
    col = lerp(col, col * 0.7, smoothstep(H * 0.12, 0.0, -p.y) * 0.25);
    over(acc, col, cover(body, aa));
    float2 rc = float2(0.0, -H);
    float lip = length((p - rc) / float2(halfW * 1.02, R * 0.3)) - 1.0;
    over(acc, wood * 1.25, cover(lip * R * 0.3, aa));
    float bowl = length((p - rc - float2(0.0, 0.2)) / float2(halfW * 0.8, R * 0.21)) - 1.0;
    over(acc, wood * 0.42, cover(bowl * R * 0.21, aa));
    float2 mc = rc + float2(0.0, 0.6 - sq * 0.2);
    float mochi = length((p - mc) / float2(halfW * (0.64 + 0.1 * sq), R * (0.2 - 0.06 * sq) + 1.0)) - 1.0;
    mochi = max(mochi, (p.y - (rc.y + R * 0.2)));
    float3 mcol = float3(1.0, 0.99, 0.96) * (0.88 + 0.12 * saturate(-(p.y - mc.y) * 0.5 + 0.5));
    over(acc, mcol, cover(mochi * R * 0.2, aa));
    return acc * inp.a.w;
}

float4 mooncakeF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z;
    int bites = int(inp.b.z + 0.5);
    bool held = inp.c.x > 0.5;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float a = atan2(p.y, p.x);
    float2 q = held ? p : p / float2(1.0, 0.6);
    float rr = length(q);
    float d = rr - (R + 0.45 * cos(a * 12.0));
    for (int i = 0; i < 4; i++) {
        if (i < bites) {
            float ang = -1.5708 + (float(i) - 1.5) * 0.55;
            d = max(d, -(length(q - float2(cos(ang), sin(ang)) * R * 1.02) - R * 0.36));
        }
    }
    float3 gold = float3(0.95, 0.64, 0.28);
    float3 deep = float3(0.66, 0.36, 0.13);
    float3 col;
    if (held) {
        float edge = smoothstep(R * 0.68, R * 0.95, rr);
        col = lerp(gold, deep, edge * 0.7);
        float ring = abs(rr - R * 0.62) - 0.35;
        col = lerp(col, gold * 1.18, (1.0 - smoothstep(0.0, 0.6, ring)) * 0.8);
        float pa = atan2(p.y, p.x);
        float petal = rr - R * (0.22 + 0.16 * abs(cos(pa * 2.0)));
        col = lerp(col, gold * 1.2, (1.0 - smoothstep(-0.2, 0.4, petal)) * 0.85);
        col *= 0.92 + 0.14 * saturate(-p.y / R * 0.5 + 0.5);
        float inBite = 0.0;
        for (int j = 0; j < 4; j++) {
            if (j < bites) {
                float ang = -1.5708 + (float(j) - 1.5) * 0.55;
                float bd = length(q - float2(cos(ang), sin(ang)) * R * 1.02) - R * 0.36;
                inBite = max(inBite, 1.0 - smoothstep(0.0, 1.1, bd));
            }
        }
        col = lerp(col, float3(0.72, 0.5, 0.3), inBite * 0.9);
        float yolk = length(p - float2(0.0, -R * 0.1)) - R * 0.28;
        col = lerp(col, float3(0.98, 0.62, 0.15), inBite * (1.0 - smoothstep(-0.2, 0.4, yolk)));
    } else {
        float side = step(0.0, p.y - 0.3);
        col = lerp(gold, deep, side);
        float ring = abs(length(p / float2(1.0, 0.6)) - R * 0.6) - 0.3;
        col = lerp(col, gold * 1.15, (1.0 - smoothstep(0.0, 0.5, ring)) * (1.0 - side) * 0.8);
    }
    over(acc, col, cover(held ? d : d * 0.6, aa));
    return acc * inp.a.w;
}

// ---------------------------------------------------------------- Sakura (20)
float4 blossomF(float2 p, float R, float rot, float aa) {
    float2 q = rot2(p, rot);
    float r = length(q);
    float a = atan2(q.y, q.x);
    float sector = 6.2831853 / 5.0;
    float pa = (a + 31.415926) - sector * floor((a + 31.415926) / sector) - sector * 0.5;
    float2 pq = float2(cos(pa), sin(pa)) * r;
    float petal = (length((pq - float2(R * 0.55, 0.0)) / float2(0.5, 0.4)) - R) * 0.4;
    petal = max(petal, -(length(pq - float2(R * 1.08, 0.0)) - R * 0.14));
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float3 col = lerp(float3(0.96, 0.64, 0.74), float3(1.0, 0.95, 0.96), smoothstep(R * 0.15, R * 0.85, r));
    col *= 0.94 + 0.06 * cos(pa * 18.0);
    over(acc, col, cover(petal, aa));
    over(acc, float3(0.86, 0.36, 0.5), cover(r - R * 0.24, aa));
    for (int i = 0; i < 7; i++) {
        float sa = float(i) * 0.8976 + 0.3;
        float2 tip = float2(cos(sa), sin(sa)) * R * 0.42;
        float hb;
        over(acc, float3(0.95, 0.62, 0.7), cover(sdSeg(q, float2(0.0, 0.0), tip, hb) - 0.14, aa));
        over(acc, float3(1.0, 0.86, 0.42), cover(length(q - tip) - 0.36, aa));
    }
    return acc;
}

float4 sprigF(SpOut inp, float aa) {
    float2 p = inp.local / inp.a.z;
    aa /= inp.a.z;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float3 bark = float3(0.36, 0.24, 0.19);
    float hb;
    float twig = sdSeg(p, float2(0.0, 0.0), float2(9.0, 5.0), hb) - lerp(1.5, 1.25, hb);
    twig = min(twig, sdSeg(p, float2(9.0, 5.0), float2(27.0, 5.6), hb) - lerp(1.25, 1.0, hb));
    twig = min(twig, sdSeg(p, float2(27.0, 5.6), float2(40.0, 9.5), hb) - lerp(1.0, 0.5, hb));
    twig = min(twig, sdSeg(p, float2(8.0, 4.6), float2(12.0, 14.0), hb) - lerp(0.9, 0.55, hb));
    float3 bc = bark * (0.85 + 0.3 * saturate((5.0 - p.y) * 0.25));
    over(acc, bc, cover(twig, aa));
    over(acc, bark * 0.7, cover(length(p - float2(18.5, 5.1)) - 0.9, aa) * 0.6);
    float leaf = length(rot2(p - float2(30.0, 3.0), -0.6) / float2(2.9, 1.1)) - 1.0;
    over(acc, float3(0.52, 0.66, 0.3), cover(leaf * 1.1, aa));
    float bud = length((p - float2(42.5, 10.2)) / float2(1.6, 1.15)) - 1.0;
    over(acc, float3(0.92, 0.46, 0.6), cover(bud * 1.2, aa));
    float4 b;
    b = blossomF(p - float2(36.0, 12.0), 5.2, 0.3, aa); acc = b + acc * (1.0 - b.a);
    b = blossomF(p - float2(41.0, 6.5), 4.4, 1.1, aa);  acc = b + acc * (1.0 - b.a);
    b = blossomF(p - float2(12.5, 15.5), 5.0, 0.7, aa); acc = b + acc * (1.0 - b.a);
    b = blossomF(p - float2(2.5, 6.5), 3.6, 2.0, aa);   acc = b + acc * (1.0 - b.a);
    return acc * inp.a.w;
}

// ---------------------------------------------------------------- Rain (21..23)
float4 dropF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z;
    float el = inp.b.z;
    float2 q = float2(p.x, p.y < 0.0 ? p.y / (1.0 + el * 2.0) : p.y);
    float r = length(q) / R;
    float d = (r - 1.0) * R;
    float inside = cover(d, aa);
    float bottom = saturate(q.y / R);
    float rim = smoothstep(0.5, 1.0, r);
    float a = inside * (0.1 + 0.32 * rim * (1.0 - 0.6 * bottom));
    float4 acc = float4(0.0, 0.0, 0.0, a);
    over(acc, float3(0.85, 0.9, 1.0), inside * 0.1);
    float cres = inside * smoothstep(0.45, 0.92, r) * smoothstep(0.0, 0.75, bottom);
    over(acc, float3(1.0, 1.0, 1.0), cres * 0.55);
    float hl = 1.0 - smoothstep(0.0, R * 0.26 + 0.35, length(q - float2(-0.3, -0.36) * R));
    over(acc, float3(1.0, 1.0, 1.0), hl * inside);
    float sh = (1.0 - smoothstep(0.0, R * 0.5, length((p - float2(0.0, R * 0.9)) / float2(1.0, 0.45)) - R * 0.5)) * (1.0 - inside);
    acc += float4(0.0, 0.0, 0.0, sh * 0.08);
    return acc * inp.a.w;
}

float4 teruF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z, len = inp.b.w;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float hb;
    over(acc, float3(0.85, 0.82, 0.78), cover(sdSeg(p, float2(0.0, 0.0), float2(0.0, len), hb) - 0.35, aa));
    float3 cloth = float3(0.97, 0.97, 0.95);
    float2 hc = float2(0.0, len + R);
    float y0 = len + R * 1.75, y1 = len + R * 3.6;
    float t = saturate((p.y - y0) / (y1 - y0));
    float halfW = lerp(R * 0.35, R * 1.2, sqrt(t));
    float hem = y1 + 0.9 * sin(p.x / R * 7.0);
    float skirt = max(abs(p.x) - halfW, max(y0 - p.y, p.y - hem));
    float3 sc = cloth * (0.82 + 0.18 * saturate(0.6 - p.x / (halfW + 0.01) * 0.5));
    sc *= 0.93 + 0.07 * cos(p.x / max(halfW, 0.5) * 9.0);
    over(acc, sc, cover(skirt, aa));
    float head = length(p - hc) - R;
    float2 n = (p - hc) / R;
    float3 hcol = cloth * (0.8 + 0.22 * saturate(0.5 - n.x * 0.5 - n.y * 0.4));
    over(acc, hcol, cover(head, aa));
    float tie = max(abs(p.y - (len + R * 1.82)) - 0.7, abs(p.x) - R * 0.55);
    over(acc, float3(0.82, 0.12, 0.12), cover(tie, aa));
    over(acc, float3(0.82, 0.12, 0.12), cover(length((p - float2(R * 0.4, len + R * 2.0)) / float2(1.2, 0.8)) - 1.0, aa));
    float3 ink = float3(0.15, 0.13, 0.14);
    for (int i = -1; i <= 1; i += 2) over(acc, ink, cover(length(p - hc - float2(i * R * 0.36, -R * 0.08)) - R * 0.1, aa));
    float2 mc = hc + float2(0.0, R * 0.12);
    float sm = max(abs(length(p - mc) - R * 0.32) - 0.35, -(p.y - mc.y) + R * 0.05);
    over(acc, ink, cover(sm, aa));
    over(acc, float3(0.98, 0.6, 0.62), cover(length((p - hc - float2(R * 0.55, R * 0.25)) / float2(1.3, 0.8)) - R * 0.14, aa) * 0.5);
    over(acc, float3(0.98, 0.6, 0.62), cover(length((p - hc - float2(-R * 0.55, R * 0.25)) / float2(1.3, 0.8)) - R * 0.14, aa) * 0.5);
    return acc * inp.a.w;
}

float4 umbrellaF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = 40.0, H = 15.0, rimY = -50.0 + 6.0;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float hb;
    float shaft = sdSeg(p, float2(0.0, 0.0), float2(0.0, rimY - H), hb) - 0.9;
    over(acc, float3(0.78, 0.62, 0.4), cover(shaft, aa));
    float grip = sdSeg(p, float2(0.0, 2.0), float2(0.0, -11.0), hb) - 1.5;
    over(acc, float3(0.25, 0.14, 0.1) * (0.85 + 0.25 * step(0.5, frac(p.y * 0.7))), cover(grip, aa));
    float k = p.x / R;
    float top = rimY - H * (1.0 - k * k);
    float scal = 1.6 * abs(sin(k * 3.14159 * 2.5));
    float bot = rimY + 1.5 - scal;
    float canopy = max(abs(p.x) - R, max(top - p.y, p.y - bot));
    float3 red = float3(0.72, 0.1, 0.12);
    float ring = abs(abs(k) - 0.62) - 0.1;
    float3 col = lerp(red, float3(0.96, 0.94, 0.9), (1.0 - smoothstep(0.0, 0.015, ring)) * 0.95);
    col *= 0.78 + 0.3 * saturate(0.6 - k * 0.6) * saturate((p.y - top) / (H * 0.6) + 0.4);
    float ribs = abs(frac((asin(clamp(k, -1.0, 1.0)) / 3.14159 + 0.5) * 9.0) - 0.5);
    col *= 1.0 - 0.18 * (1.0 - smoothstep(0.0, 0.06, ribs));
    over(acc, col, cover(canopy, aa));
    float lip = max(abs(p.x) - R, abs(p.y - bot + 0.6) - 0.6);
    over(acc, red * 0.45, cover(lip, aa));
    over(acc, float3(0.2, 0.12, 0.1), cover(length(p - float2(0.0, rimY - H - 1.5)) - 1.6, aa));
    return acc * inp.a.w;
}

// ---------------------------------------------------------------- Autumn (24..27)
float4 acornF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float2 q = p / R;
    float w = 0.74 * (1.0 - 0.3 * saturate(q.y));
    float nut = (length(float2(q.x / w, (q.y - 0.12) / 0.98)) - 1.0) * R * w;
    float2 n = float2(q.x / w, q.y - 0.12);
    float3 brown = float3(0.56, 0.31, 0.13);
    float3 col = brown * (0.62 + 0.5 * saturate(0.55 - n.x * 0.45 - n.y * 0.3));
    col *= 0.94 + 0.06 * cos(q.x * 14.0);
    float spec = 1.0 - smoothstep(0.0, 0.22, length((n - float2(-0.42, -0.1)) / float2(0.5, 1.4)));
    col += spec * 0.45;
    over(acc, col, cover(nut, aa));
    over(acc, float3(0.25, 0.13, 0.05), cover(length(p - float2(0.0, R * 1.08)) - R * 0.12, aa));
    float2 cc = p - float2(0.0, -R * 0.52);
    float cup = max(length(cc / float2(0.86, 0.44)) - R, cc.y - R * 0.12 + 0.12 * R * (cc.x * cc.x) / (R * R));
    float2 g = float2(cc.x / (R * 0.28) + floor(cc.y / (R * 0.2)) * 0.5, cc.y / (R * 0.2));
    float sc = length(frac(g) - float2(0.5, 0.8));
    float3 capc = float3(0.66, 0.52, 0.32) * (0.8 + 0.25 * smoothstep(0.2, 0.6, sc)) * (0.85 + 0.2 * saturate(-cc.x / R));
    over(acc, capc, cover(cup, aa));
    float hb;
    over(acc, float3(0.45, 0.34, 0.2), cover(sdSeg(p, float2(0.0, -R * 0.9), float2(R * 0.18, -R * 1.3), hb) - R * 0.1, aa));
    return acc * inp.a.w;
}

float4 rakeF(SpOut inp, float aa) {
    float2 p = inp.local;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float hb;
    float3 bamboo = float3(0.8, 0.66, 0.4);
    float2 bind = float2(0.0, -15.0);
    float2 top = bind + normalize(float2(0.3, -1.0)) * 66.0;
    float hd = sdSeg(p, bind, top, hb) - 1.25;
    float3 hc = bamboo * (0.86 + 0.2 * saturate(1.0 - abs((p.x - lerp(bind.x, top.x, hb)) / 1.25)));
    hc *= 1.0 - 0.3 * (1.0 - smoothstep(0.0, 0.025, abs(frac(hb * 4.0 + 0.3) - 0.5) - 0.47));
    float t = 1e5;
    for (int i = 0; i < 11; i++) {
        float f = float(i) / 10.0 - 0.5;
        float2 tip = float2(f * 30.0, -1.5);
        float2 knee = float2(f * 27.0, -4.0);
        t = min(t, sdSeg(p, bind + float2(f * 2.0, 0.0), knee, hb) - 0.42);
        t = min(t, sdSeg(p, knee, tip + float2(-1.2 * sign(f + 0.001) * 0.2, 0.0), hb) - 0.38);
        t = min(t, sdSeg(p, tip, tip + float2(-0.8, 1.6), hb) - 0.35);
    }
    over(acc, bamboo * 0.92, cover(t, aa));
    float k = p.x / 15.0;
    float strip = max(abs(p.y - (-9.0 + 1.6 * k * k)) - 0.55, abs(p.x) - 14.0);
    over(acc, bamboo * 0.75, cover(strip, aa));
    over(acc, hc, cover(hd, aa));
    over(acc, float3(0.45, 0.2, 0.15), cover(sdSeg(p, bind + float2(-1.6, 1.0), bind + float2(1.6, -1.0), hb) - 0.9, aa));
    return acc * inp.a.w;
}

float4 pumpkinF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z;
    int face = int(inp.b.z + 0.5);
    float fl = inp.b.w;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float2 c = float2(0.0, -R * 0.86);
    float2 q = (p - c) / R;
    float d = 1e5;
    float rib = 0.0;
    for (int i = -2; i <= 2; i++) {
        float2 rc = float2(float(i) * 0.36, 0.0);
        float rw = 0.5 - 0.06 * abs(float(i));
        float di = length((q - rc) / float2(rw, 0.86)) - 1.0;
        if (di < d) { rib = (q.x - rc.x) / rw; d = di; }
    }
    d *= R * 0.45;
    float3 orange = float3(0.96, 0.5, 0.08);
    float3 col = orange * (0.55 + 0.55 * (1.0 - rib * rib * 0.7)) * (0.8 + 0.3 * saturate(-q.y * 0.6 + 0.4));
    col = lerp(col, float3(0.6, 0.22, 0.03), smoothstep(0.6, 1.0, abs(rib)) * 0.6);
    col += float3(0.3, 0.12, 0.0) * fl * (1.0 - smoothstep(0.0, 0.8, length(q)));
    over(acc, col, cover(d, aa));
    float hb;
    float st = sdSeg(p, c + float2(0.0, -R * 0.7), c + float2(R * 0.16, -R * 1.12), hb) - lerp(R * 0.13, R * 0.09, hb);
    over(acc, float3(0.36, 0.4, 0.16) * (0.8 + 0.3 * hb), cover(st, aa));
    float hole = 1e5;
    float2 f = q;
    if (face == 1) {
        hole = min(hole, length((f - float2(-0.33, -0.18)) / float2(1.0, 1.2)) - 0.15);
        hole = min(hole, length((f - float2(0.33, -0.18)) / float2(1.0, 1.2)) - 0.15);
        float m = length(f - float2(0.0, -0.05)) - 0.52;
        hole = min(hole, max(m, -(length(f - float2(0.0, -0.28)) - 0.56)));
    } else {
        for (int e = -1; e <= 1; e += 2) {
            float2 ec = f - float2(e * 0.34, -0.24);
            float tri = max(max(-ec.y - 0.13, ec.y * 0.55 + ec.x * float(e) * 0.95 - 0.07), ec.y * 0.55 - ec.x * float(e) * 0.95 - 0.07);
            if (face == 2) tri = max(max(ec.y - 0.1, -ec.y * 0.6 + ec.x * 0.95 - 0.08), -ec.y * 0.6 - ec.x * 0.95 - 0.08);
            hole = min(hole, tri);
        }
        float2 nc = f;
        hole = min(hole, max(max(nc.y - 0.06, -nc.y * 0.6 + nc.x - 0.04), -nc.y * 0.6 - nc.x - 0.04));
        float my = 0.3 + 0.12 * f.x * f.x * 2.0;
        float mouth = max(abs(f.y - my) - 0.11, abs(f.x) - 0.5);
        float teeth = max(abs(frac(f.x * 3.2 + 0.25) - 0.5) - 0.18, (f.y - my + 0.11) * (frac(f.x * 1.6 + 0.12) > 0.5 ? 1.0 : -1.0) - 0.06);
        mouth = max(mouth, -max(teeth, abs(f.x) - 0.4));
        hole = min(hole, mouth);
    }
    float3 glowc = lerp(float3(1.0, 0.55, 0.1), float3(1.0, 0.92, 0.55), saturate(fl - 0.4));
    float inner = cover(hole * R, aa);
    over(acc, float3(0.5, 0.16, 0.02), cover((hole - 0.03) * R, aa) * step(d, 0.0));
    over(acc, glowc * (0.75 + 0.35 * fl), inner * step(d, 0.0));
    return acc * inp.a.w;
}

float4 batF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z, flap = inp.b.z, dir = inp.b.w;
    p.x *= dir;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float3 ink = float3(0.08, 0.05, 0.1);
    float body = length((p - float2(0.1 * R, 0.0)) / float2(0.55, 0.42)) - R;
    body = min(body * 0.42, length(p - float2(0.55 * R, -0.18 * R)) - R * 0.33);
    float d = body;
    for (int i = -1; i <= 1; i += 2) {
        float2 w = float2(abs(p.x - 0.1 * R), p.y);
        if ((p.x - 0.1 * R) * float(i) < 0.0) continue;
        float u = (w.x - 0.2 * R) / (2.5 * R);
        if (u < 0.0 || u > 1.0) continue;
        float lift = flap * 1.3 * R * u;
        float le = -lift - 0.35 * R * sin(3.14159 * u) * (1.0 - 0.4 * flap);
        float te = le + R * 1.0 * pow(max(1.0 - u, 0.0), 0.6) - R * 0.32 * abs(sin(3.14159 * 3.0 * u)) * (1.0 - u * 0.3);
        float dw = max(le - w.y, w.y - te);
        d = min(d, dw * 0.7);
    }
    for (int e = 0; e < 2; e++) {
        float2 ec = p - float2(0.5 * R + float(e) * 0.22 * R, -0.5 * R);
        float tri = max(max(ec.y - 0.12 * R, -ec.y * 0.4 + ec.x - 0.06 * R), -ec.y * 0.4 - ec.x - 0.06 * R);
        d = min(d, max(tri, -0.42 * R - ec.y));
    }
    over(acc, ink, cover(d, aa));
    return acc * inp.a.w;
}

// ---------------------------------------------------------------- Qixi (28..30)
float4 milkyWayF(SpOut inp, float aa) {
    float2 size = inp.c.xy;
    float2 uv = inp.local / max(size, float2(1.0, 1.0)) + 0.5;
    if (any(uv < 0.0) || any(uv > 1.0)) return float4(0.0, 0.0, 0.0, 0.0);
    uint tw = 0, th = 0;
    g_sky.GetDimensions(tw, th);
    float3 c = tw > 1 ? g_sky.SampleLevel(g_sampler, uv, 0).rgb : float3(0.0, 0.0, 0.0);
    float f = smoothstep(0.0, 0.12, uv.x) * smoothstep(1.0, 0.88, uv.x) * smoothstep(0.0, 0.2, uv.y) * smoothstep(1.0, 0.8, uv.y);
    float wy = inp.a.y - inp.local.x * sin(inp.b.y) + inp.local.y * cos(inp.b.y);
    f *= 1.0 - smoothstep(inp.c.z, max(inp.c.w, inp.c.z + 1.0), wy);
    c = c * 1.25;
    return float4(c * f * inp.a.w, 0.0);
}

static const float2 sasaHooks[12] = {
    float2(-34, -98), float2(30, -112), float2(-14, -150), float2(52, -86),
    float2(-58, -82), float2(14, -158), float2(-44, -142), float2(40, -148),
    float2(8, -122), float2(-24, -120), float2(62, -124), float2(-64, -118)
};

float sasaLeaf(float2 p, float2 b, float2 d, float L, float W, out float t, out float c) {
    float2 n = float2(-d.y, d.x);
    float s = dot(p - b, d);
    c = dot(p - b, n);
    t = saturate(s / L);
    c -= 0.05 * L * t * t * sign(d.x + 1e-3);
    float w = W * pow(max(sin(3.14159 * pow(t, 0.55)), 0.0), 0.8) + 0.15;
    return max(abs(c) - w * 0.5, max(-s, s - L));
}

float4 sasaF(SpOut inp, float aa) {
    float2 p = inp.local;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float hb;
    float3 culm = float3(0.42, 0.6, 0.26);
    float H = 190.0;
    float2 top = float2(-6.0, -H);
    float stalk = sdSeg(p, float2(0.0, 0.0), top, hb) - lerp(2.7, 1.1, hb);
    float sx = (p.x - lerp(0.0, top.x, hb)) / lerp(2.7, 1.1, hb);
    float3 sc = culm * (0.75 + 0.4 * saturate(1.0 - abs(sx - 0.25)));
    float node = 1.0 - smoothstep(0.0, 0.01, abs(frac(hb * 8.0 + 0.3) - 0.5) - 0.488);
    sc = lerp(sc, culm * 0.55, node);
    float br = 1e5;
    for (int i = 0; i < 12; i++) {
        float2 h = sasaHooks[i];
        float2 root = float2(top.x * (-h.y / H), h.y + 18.0);
        br = min(br, sdSeg(p, root, h, hb) - lerp(0.85, 0.45, hb));
    }
    float lv = 1e5, lt = 0.0, lc = 0.0, li = 0.0;
    for (int i2 = 0; i2 < 13; i2++) {
        float2 h = i2 < 12 ? sasaHooks[min(i2, 11)] : top;
        float side = i2 < 12 ? sign(h.x) : 1.0;
        int nl = i2 < 12 ? 5 : 7;
        for (int j = 0; j < 7; j++) {
            if (j >= nl) break;
            float hsh = frac(sin(float(i2 * 7 + j) * 12.9898) * 43758.5453);
            float a = i2 < 12 ? (-0.55 + float(j) * 0.46 + hsh * 0.25) : (-2.6 + float(j) * 0.62 + hsh * 0.2);
            float2 d = float2(cos(a) * side, sin(a));
            float L = (i2 < 12 ? 17.0 : 15.0) + hsh * 6.0;
            float t, c;
            float dl = sasaLeaf(p, h + d * 1.2, d, L, 4.2 + hsh * 0.8, t, c);
            if (dl < lv) { lv = dl; lt = t; lc = c; li = hsh; }
        }
    }
    over(acc, culm * 0.72, cover(br, aa));
    over(acc, sc, cover(stalk, aa));
    float3 leaf = lerp(float3(0.22, 0.46, 0.18), float3(0.36, 0.58, 0.22), li);
    leaf *= 0.82 + 0.3 * lt;
    leaf *= 0.92 + 0.14 * saturate(lc / 2.0 + 0.5);
    leaf = lerp(leaf, leaf * 1.3, smoothstep(0.35, 0.0, abs(lc)) * (1.0 - lt) * 0.5);
    over(acc, leaf, cover(lv, aa));
    return acc * inp.a.w;
}

static const float3 tanzakuColors[5] = {
    float3(0.86, 0.22, 0.24),
    float3(0.2, 0.42, 0.78),
    float3(0.96, 0.8, 0.26),
    float3(0.97, 0.96, 0.92),
    float3(0.58, 0.32, 0.68)
};

float4 tanzakuF(SpOut inp, float aa) {
    float2 p = inp.local;
    float L = inp.a.z;
    int ci = clamp(int(inp.b.z + 0.5), 0, 4);
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float hb;
    over(acc, float3(0.9, 0.86, 0.78), cover(sdSeg(p, float2(0.0, 0.0), float2(0.0, 4.0), hb) - 0.3, aa));
    float W = 6.2;
    float strip = max(abs(p.x) - W, max(4.0 - p.y, p.y - (4.0 + L)));
    float3 c = tanzakuColors[ci];
    c *= 0.9 + 0.12 * saturate(0.5 - p.x / W * 0.5);
    c *= 0.97 + 0.03 * sin(p.y * 1.7 + p.x * 0.4);
    over(acc, c, cover(strip, aa));
    over(acc, float3(0.2, 0.15, 0.12), cover(length(p - float2(0.0, 5.6)) - 0.6, aa) * 0.6);
    return acc * inp.a.w;
}

// ---------------------------------------------------------------- NewYear (11..15)
float4 lanternF(SpOut inp, float aa, float time) {
    float2 p = inp.local;
    float R = inp.a.z, len = inp.b.w, seed = inp.b.z;
    int style = int(inp.c.x + 0.5);
    float flick = inp.c.y;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float3 gold = float3(0.96, 0.74, 0.3);
    float2 rad = style == 1 ? float2(R * 0.72, R * 1.3) : float2(R * 1.0, R * 0.84);
    float capH = R * 0.2;
    float2 bc = float2(0.0, len + capH + rad.y);
    float2 q = (p - bc) / rad;
    float body = (length(q) - 1.0) * min(rad.x, rad.y);
    float2 gq = (p - bc) / (rad * 1.5);
    float g = exp(-dot(gq, gq) * 1.6) * 0.34 * flick;
    acc = float4(float3(1.0, 0.36, 0.12) * g, g * 0.55);
    over(acc, float3(0.4, 0.06, 0.05), cover(abs(p.x) - 0.38, aa) * step(p.y, len + 0.5) * step(-1.0, p.y));
    if (body < aa * 2.0) {
        float r2 = saturate(dot(q, q));
        float lon = q.x / sqrt(max(1.0 - q.y * q.y, 0.05));
        float ribs = abs(frac(lon * (style == 1 ? 3.5 : 3.0) + 0.5) - 0.5);
        float inner = (1.0 - r2) * flick;
        float3 col = lerp(float3(0.5, 0.02, 0.03), float3(1.0, 0.36, 0.14), smoothstep(0.0, 0.9, inner));
        col = lerp(col, float3(1.0, 0.78, 0.46), smoothstep(0.55, 1.0, inner) * 0.55);
        col *= 1.0 - 0.32 * (1.0 - smoothstep(0.0, 0.07, ribs));
        over(acc, col, cover(body, aa));
    }
    float topC = sdBox(p - float2(0.0, len + capH * 0.5), float2(rad.x * 0.46, capH * 0.55), 0.6);
    float botY = len + capH + rad.y * 2.0;
    float botC = sdBox(p - float2(0.0, botY + capH * 0.45), float2(rad.x * 0.38, capH * 0.5), 0.6);
    float3 capCol = gold * (0.75 + 0.35 * saturate(0.5 - p.x / (rad.x * 0.5)));
    over(acc, capCol, cover(topC, aa));
    over(acc, capCol, cover(botC, aa));
    float ty = p.y - (botY + capH);
    if (ty > 0.0 && ty < R * 1.15) {
        float w = 0.8 + ty * 0.28;
        float sway = sin(time * 2.0 + seed * 20.0) * ty * 0.04;
        float tx = p.x - sway;
        float threads = 0.75 + 0.25 * sin(tx * 9.0);
        float td = abs(tx) - w;
        over(acc, float3(0.82, 0.09, 0.07) * threads, cover(td, aa) * (1.0 - smoothstep(R * 0.9, R * 1.15, ty)));
        over(acc, gold, cover(length(p - float2(0.0, botY + capH + 1.2)) - 1.3, aa));
    }
    return acc * inp.a.w;
}

float4 skyLanternF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z;
    float flick = inp.c.x;
    float t = saturate((p.y + R) / (R * 1.9));
    float halfW = lerp(R * 0.78, R * 0.56, t);
    float d = max(abs(p.x) - halfW, max(-R - p.y, p.y - R * 0.9));
    float top = length((p - float2(0.0, -R * 0.55)) / float2(R * 0.78, R * 0.5)) - 1.0;
    d = p.y < -R * 0.55 ? top * R * 0.5 : d;
    float3 paper = lerp(float3(0.98, 0.6, 0.26), float3(1.0, 0.9, 0.62), t * t) * flick;
    paper *= 0.9 + 0.1 * sin(p.x / max(halfW, 0.1) * 6.0);
    float cv = cover(d, aa);
    float2 gq = p / float2(R * 1.2, R * 1.3);
    float glow = exp(-dot(gq, gq) * 1.3) * 0.42 * flick;
    float4 acc = float4(float3(1.0, 0.55, 0.2) * glow, glow * 0.35);
    over(acc, paper, cv);
    float flame = length((p - float2(0.0, R * 0.78)) / float2(R * 0.2, R * 0.3)) - 1.0;
    over(acc, float3(1.0, 0.95, 0.75), cover(flame * R * 0.2, aa) * flick);
    return acc * inp.a.w;
}

float4 crackerF(SpOut inp, float aa) {
    float2 p = inp.local;
    int n = int(inp.b.z + 0.5), left = int(inp.b.w + 0.5);
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float fuseEnd = 8.0 + float(n - 1) * 3.4 + 3.0;
    over(acc, float3(0.35, 0.22, 0.12), cover(abs(p.x) - 0.4, aa) * step(p.y, fuseEnd) * step(-2.0, p.y));
    for (int k = n - 1; k >= n - left; k--) {
        float y = 8.0 + float(n - 1 - k) * 3.4;
        float s = (k % 2 == 0) ? -1.0 : 1.0;
        float2 a = float2(0.6 * s, y);
        float2 b = float2(5.2 * s, y + 2.6);
        float hb;
        float d = sdSeg(p, a, b, hb) - 1.25;
        float band = step(abs(hb - 0.5), 0.12);
        float3 col = lerp(float3(0.82, 0.08, 0.06), float3(0.95, 0.75, 0.32), band);
        col *= 0.75 + 0.35 * saturate(0.5 - (p.y - y) * 0.4);
        over(acc, col, cover(d, aa));
    }
    return acc * inp.a.w;
}

float4 qingF(SpOut inp, float aa) {
    float2 p = inp.local;
    float R = inp.a.z;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float2 rp = p - float2(0.0, -R - 5.0);
    float env = sdBox(rp, float2(3.6, 4.8), 0.6);
    float3 red = float3(0.86, 0.1, 0.09) * (0.85 + 0.25 * saturate(0.5 - rp.x / 4.0));
    over(acc, red, cover(env, aa));
    over(acc, float3(0.98, 0.78, 0.32), cover(abs(length(rp - float2(0.0, 0.6)) - 1.7) - 0.4, aa));
    over(acc, float3(0.98, 0.78, 0.32), cover(abs(env + 0.7) - 0.25, aa) * 0.8);
    float a = atan2(p.y, p.x);
    float r = R * (1.0 + 0.07 * sin(a * 9.0) + 0.04 * sin(a * 17.0 + 1.3));
    float d = length(p) - r;
    float2 q = p / R;
    float3 n = float3(q.x, -q.y, sqrt(max(1.0 - dot(q, q), 0.0)));
    float lit = saturate(dot(n, normalize(float3(-0.5, 0.6, 0.6))) * 0.6 + 0.5);
    float3 leaf = lerp(float3(0.3, 0.58, 0.18), float3(0.72, 0.9, 0.42), lit);
    float layers = abs(frac(length(p - float2(R * 0.3, R * 0.6)) / (R * 0.32)) - 0.5);
    leaf *= 0.86 + 0.14 * smoothstep(0.0, 0.2, layers);
    float hb;
    float vein = sdSeg(p, float2(0.0, R * 0.9), float2(-R * 0.2, -R * 0.6), hb);
    leaf = lerp(leaf, float3(0.85, 0.95, 0.7), (1.0 - smoothstep(0.0, 0.7, vein)) * 0.5);
    over(acc, leaf, cover(d, aa));
    over(acc, float3(0.86, 0.1, 0.09), cover(sdBox(p - float2(0.0, -R * 0.92), float2(R * 0.25, 1.0), 0.4), aa));
    return acc * inp.a.w;
}

float4 scrollF(SpOut inp, float aa) {
    float2 p = inp.local;
    float w = inp.a.z * 0.5, len = inp.b.w * inp.b.z;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float paper = sdBox(p - float2(0.0, len * 0.5 + 1.0), float2(w, len * 0.5 + 0.5), 0.3);
    float3 red = float3(0.78, 0.07, 0.07) * (0.9 + 0.12 * saturate(0.5 - p.x / w));
    float border = max(paper, -(sdBox(p - float2(0.0, len * 0.5 + 1.0), float2(w - 1.6, len * 0.5 - 1.2), 0.3)));
    over(acc, red, cover(paper, aa));
    over(acc, float3(0.95, 0.74, 0.3), cover(abs(border + 0.8) - 0.35, aa) * step(-0.1, border + 1.6));
    for (int e = 0; e < 2; e++) {
        float y = e == 0 ? 0.0 : len + 1.5;
        float rod = sdBox(p - float2(0.0, y), float2(w + 2.6, 1.3), 1.2);
        float3 wood = float3(0.42, 0.2, 0.1) * (0.8 + 0.4 * saturate(0.5 - (p.y - y) * 0.4));
        over(acc, wood, cover(rod, aa));
        for (int s = -1; s <= 1; s += 2) over(acc, float3(0.95, 0.74, 0.3), cover(length(p - float2(s * (w + 2.8), y)) - 1.5, aa));
    }
    return acc * inp.a.w;
}

float4 festiveF(SpOut inp) {
    float aa = 0.8 / max(u_scale, 1.0);
    int k = int(inp.b.x + 0.5);
    if (k == 15) return scrollF(inp, aa);
    if (k == 16) return moonF(inp, aa);
    if (k == 17) return rabbitLanternF(inp, aa, u_time);
    if (k == 18) return mortarF(inp, aa);
    if (k == 19) return mooncakeF(inp, aa);
    if (k == 20) return sprigF(inp, aa);
    if (k == 21) return dropF(inp, aa);
    if (k == 22) return teruF(inp, aa);
    if (k == 23) return umbrellaF(inp, aa);
    if (k == 24) return acornF(inp, aa);
    if (k == 25) return rakeF(inp, aa);
    if (k == 26) return pumpkinF(inp, aa);
    if (k == 27) return batF(inp, aa);
    if (k == 28) return milkyWayF(inp, aa);
    if (k == 29) return sasaF(inp, aa);
    if (k == 30) return tanzakuF(inp, aa);
    if (k == 11) return lanternF(inp, aa, u_time);
    if (k == 12) return skyLanternF(inp, aa);
    if (k == 13) return crackerF(inp, aa);
    return qingF(inp, aa);
}

float4 spriteF(SpOut inp) : SV_Target {
    float k = inp.b.x;
    if (u_pad == 1) {
        int kk = int(k + 0.5);
        float2 wpos = kk >= 11 ? festiveWorld(inp) : ((kk == 7 || kk == 9 || kk == 10) ? inp.local : inp.a.xy + inp.local);
        if (occluded(wpos)) discard;
    }
    if (int(k + 0.5) >= 11) return festiveF(inp);
    if (int(k + 0.5) == 10) {
        float t = saturate((inp.local.y - inp.a.y) / max(inp.c.y, 1.0));
        float a = inp.a.w * lerp(1.0, 0.8, t * t);
        float3 zen = inp.b.yzw;
        float3 hor = zen * 2.0 + float3(0.11, 0.05, 0.015) * inp.c.z;
        float3 col = lerp(zen, hor, smoothstep(0.4, 1.0, t));
        col += (hash21(floor(inp.local)) - 0.5) / 255.0;
        return float4(col * a, a);
    }
    float r = inp.a.z;
    float alpha = inp.a.w;
    float aa = 0.8 / max(u_scale, 1.0);
    float2 p = inp.local;
    float d = length(p);
    if (k < 0.5) {
        float irr = inp.b.w;
        float ang = atan2(p.y, p.x) + inp.b.y;
        float rr = r * (1.0 + irr * (vnoise(float2(ang * 1.6 + inp.b.z, inp.b.z)) - 0.5) * 1.3);
        float cv = cover(d - rr, aa);
        if (cv <= 0.0) discard;
        float2 dd = float2(p.x, -p.y) / rr;
        float3 col = snowLit(dd * 0.98, rot2(p, inp.b.y) * (2.4 / max(r * 0.35, 1.0)) + inp.b.z, inp.b.z, u_time);
        col *= 1.0 - 0.12 * saturate(p.y / rr);
        float halo = (1.0 - smoothstep(0.0, 1.6, d - rr)) * 0.14 * (1.0 - cv);
        return float4(col * cv, cv + halo) * alpha;
    }
    if (k < 1.5) {
        float a = exp(-d * d / max(r * r * 0.45, 0.01)) * alpha;
        return float4(float3(0.97, 0.98, 1.0) * a, a);
    }
    if (k < 2.5) {
        float2 q = p / float2(max(r, 0.1), max(r * inp.b.w, 0.1));
        float a = (1.0 - smoothstep(0.15, 1.0, length(q))) * alpha;
        return float4(inp.c.rgb * a, a);
    }
    if (k < 3.5) {
        float2 q = rot2(p, -inp.b.y);
        float hot = inp.b.z;
        float hb;
        float body = min(length(q - float2(0.0, -r * 0.35)) - r, sdSeg(q, float2(0.0, -r * 0.4), float2(0.0, -r * 2.25), hb) - r * (1.0 - hb * 0.82));
        float sock = sdBox(q - float2(0.0, r * 0.95), float2(r * 0.62, r * 0.55), 0.35);
        float cb = cover(body, aa);
        float cs = cover(sock, aa);
        float4 acc = float4(0.0, 0.0, 0.0, 0.0);
        float t = saturate(1.0 - length(q - float2(0.0, -r * 0.9)) / (r * 1.6));
        float3 glass = lerp(inp.c.rgb * 0.75, lerp(inp.c.rgb, float3(1.0, 0.98, 0.92), 0.65), t * (0.4 + 0.6 * hot));
        glass += 0.25 * pow(saturate(1.0 - length(q - float2(-r * 0.4, -r * 1.2)) / (r * 0.5)), 2.0);
        over(acc, glass, cb);
        float3 sc = float3(0.11, 0.2, 0.13) * (0.8 + 0.4 * saturate(-q.x / r));
        over(acc, sc, cs);
        return acc * alpha;
    }
    if (k < 4.5) {
        float2 q = p / float2(1.0, max(inp.b.w, 0.05));
        float dd = dot(q, q) / max(r * r, 0.01);
        float a = saturate((exp(-dd * 9.0) * 0.78 + exp(-dd * 3.0) * 0.34) * alpha);
        float3 rgb = saturate(inp.c.rgb) * a;
        float outA = saturate(max(a * 0.70, max(rgb.r, max(rgb.g, rgb.b))));
        return float4(rgb, outA);
    }
    if (k < 5.5) {
        float seed = inp.b.z;
        float age = inp.b.w;
        float ang = atan2(p.y, p.x);
        float rr = r * (0.62 + 0.2 * vnoise(float2(ang * 2.3 + seed, seed)) + 0.16 * pow(abs(vnoise(float2(ang * 6.5 + seed * 3.0, 1.7))), 3.0));
        float body = d - rr;
        float streak = pow(abs(vnoise(float2(ang * 8.0 + seed * 5.0, seed * 0.7))), 2.5);
        body = min(body, d - (rr + r * 0.26 * streak) + r * 0.02);
        for (int i = 0; i < 7; i++) {
            float h1 = frac(sin(seed * 12.9 + i * 78.2) * 43758.5);
            float h2 = frac(sin(seed * 4.1 + i * 31.7) * 24634.6);
            float a2 = h1 * 6.2831;
            float2 c = float2(cos(a2), sin(a2)) * r * (1.0 + 0.45 * h2);
            body = min(body, length(p - c) - r * (0.04 + 0.07 * h2));
        }
        body += (vnoise(p * 0.42 + seed * 7.0) - 0.5) * r * 0.07 + (vnoise(p * 1.1 + seed) - 0.5) * 1.1;
        for (int j = 0; j < 3; j++) {
            float h1 = frac(sin(seed * 7.3 + j * 51.1) * 13758.5);
            float xx = (h1 - 0.5) * r * 1.0;
            float hb;
            float dr = sdSeg(p, float2(xx, r * 0.3), float2(xx, r * (0.5 + 0.9 * age * (0.4 + h1))), hb) - r * 0.06 * (1.0 - hb * 0.45);
            body = min(body, dr);
        }
        float cv = cover(body, aa * 2.2);
        if (cv <= 0.0 && body > 3.0) discard;
        float th = saturate(-body / (r * 0.45));
        float2 dir = p / max(d, 0.001);
        float slope = (1.0 - th);
        float lit = dot(dir, float2(-0.55, -0.83)) * slope;
        float3 col = lerp(float3(0.82, 0.88, 0.97), float3(0.99, 0.995, 1.0), smoothstep(0.0, 0.7, th));
        col += lit * float3(0.10, 0.09, 0.07);
        col += (vnoise(p * 0.9 + seed) - 0.5) * 0.09 + (vnoise(p * 2.6) - 0.5) * 0.05;
        float g = hash21(floor(p * 1.3) + seed);
        col += step(0.988, g) * (0.5 + 0.5 * sin(u_time * 5.0 + g * 60.0)) * 0.35;
        float rim = (1.0 - smoothstep(0.0, 2.4, body)) * 0.18 * (1.0 - cv);
        float a = cv * lerp(0.5, 0.97, smoothstep(0.0, 0.55, th));
        return float4(col * a, a + rim) * alpha;
    }
    if (k < 6.5) {
        float2 q = rot2(p, inp.b.y) / max(r, 0.1);
        float s = exp(-abs(q.x) * 9.0) * exp(-abs(q.y) * 1.6) + exp(-abs(q.y) * 9.0) * exp(-abs(q.x) * 1.6);
        s += exp(-dot(q, q) * 6.0) * 0.8;
        float a = s * alpha;
        float3 rgb = saturate(inp.c.rgb) * saturate(a);
        float outA = saturate(max(saturate(a) * 0.85, max(rgb.r, max(rgb.g, rgb.b))));
        return float4(rgb, outA);
    }
    int ki = int(k + 0.5);
    if (ki == 8) {
        float2 q = p / max(r, 0.1);
        float n = vnoise(q * 1.7 + inp.b.z * 3.1 + u_time * 0.03) * 0.6 + vnoise(q * 4.1 - inp.b.z) * 0.4;
        float a = saturate(1.0 - length(q) * (0.85 + 0.5 * n));
        a = a * a * alpha;
        return float4(inp.c.rgb * a, a);
    }
    if (ki == 9) {
        float hb;
        float dw = sdSeg(p, inp.a.xy, inp.c.xy, hb);
        float w = max(inp.a.z, 0.1);
        float core = exp(-(dw * dw) / (w * w) * 1.5);
        float halo = exp(-dw / (w * 2.5)) * 0.35;
        float taper = lerp(1.0, pow(hb, 1.8), inp.c.z);
        float3 rgb = saturate(inp.b.yzw * (core + halo) * alpha * taper);
        float m = max(rgb.r, max(rgb.g, rgb.b));
        return float4(rgb, saturate(max(m, m * 0.85)));
    }
    float hb;
    float dw = sdSeg(p, inp.a.xy, inp.c.xy, hb) - inp.a.z;
    float cv = cover(dw, aa);
    float3 wc = (inp.b.y + inp.b.z + inp.b.w > 0.0) ? inp.b.yzw : float3(0.06, 0.09, 0.07);
    return float4(wc * cv, cv) * alpha;
}
