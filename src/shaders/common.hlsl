cbuffer Uniforms : register(b0) {
    float2 u_origin;
    float2 u_size;
    float u_time;
    float u_scale;
    int u_occN;
    int u_pad;
};

struct Flake {
    float4 a; // x, y, size, alpha
    float4 b; // rot, kind, seed, pad
    float4 c; // vx, vy, occ, pad
};

struct Pile {
    float4 p0; // x0, y, n, off
    float4 p1; // r, cap, rank, kind
    float4 p2; // alpha, pad, seed, mat
};

StructuredBuffer<Flake> g_flakes : register(t0);
StructuredBuffer<float4> g_occ : register(t1);
StructuredBuffer<Pile> g_piles : register(t2);
StructuredBuffer<float> g_heights : register(t3);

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

bool occluded(float2 p, int count) {
    int n = min(count, u_occN);
    for (int j = 0; j < n; j++) {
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

float momijiSD(float2 p, float R, float seed, out float vein) {
    float d = length(p) - R * 0.2;
    vein = 1e5;
    for (int i = 0; i < 7; i++) {
        int k = (i + 1) / 2;
        float sgn = (i % 2 == 0) ? 1.0 : -1.0;
        float a = sgn * float(k) * 0.76 + (frac(seed * (3.1 + float(i) * 1.7)) - 0.5) * 0.14;
        float L = R * (k == 0 ? 1.0 : (k == 1 ? 0.92 : (k == 2 ? 0.72 : 0.44)));
        float2 dir = float2(cos(a), sin(a));
        float s = dot(p, dir);
        float perp = abs(p.x * dir.y - p.y * dir.x);
        float h = saturate(s / L);
        float w = R * 0.2 * (L / R + 0.3) * pow(1.0 - h, 1.2) * (0.55 + 1.7 * h);
        w += R * 0.02 * (1.0 - h) * frac(s / (R * 0.1));
        float di = s < 0.0 ? length(p) - w : (s > L ? length(p - dir * L) : perp - w);
        d = min(d, di);
        if (s > 0.0 && s < L * 0.85) vein = min(vein, perp);
    }
    float hb;
    d = min(d, sdSeg(p, float2(-R * 0.1, 0.0), float2(-R * 0.74, R * 0.05), hb) - R * 0.03 - 0.15);
    return d;
}

float ginkgoSD(float2 p, float R, float seed, out float vein) {
    float2 a = float2(-R * 0.55, 0.0);
    float2 q = p - a;
    float r = length(q);
    float th = atan2(q.y, q.x);
    float rout = R * 1.3 * (1.0 - 0.035 * (0.5 + 0.5 * cos(th * 26.0 + seed * 9.0)));
    rout -= R * 0.34 * exp(-th * th / 0.006);
    rout *= 1.0 - 0.1 * smoothstep(0.75, 1.0, abs(th));
    float d = max(r - rout, (abs(th) - 1.0) * r);
    float hb;
    d = min(d, sdSeg(p, a, a - float2(R * 0.62, R * 0.06), hb) - R * 0.035 - 0.15);
    vein = abs(frac(th * 9.0) - 0.5) / 9.0 * r;
    return d;
}

float3 leafColor(float2 p, float R, float seed, bool ginkgo) {
    float t = frac(seed * 5.3);
    if (ginkgo) {
        return lerp(float3(0.99, 0.84, 0.26), float3(0.95, 0.68, 0.12), t) * (0.92 + 0.08 * saturate(p.x / R + 0.5));
    }
    float3 tip = t < 0.4 ? float3(0.76, 0.07, 0.06) : (t < 0.75 ? float3(0.88, 0.17, 0.07) : float3(0.94, 0.4, 0.08));
    float3 mid = lerp(tip, float3(0.96, 0.6, 0.12), t > 0.86 ? 0.85 : 0.3);
    return lerp(mid, tip, smoothstep(0.1, 0.8, length(p) / R));
}

// ---------------------------------------------------------------- flakes
struct FlakeOut {
    float4 pos : SV_Position;
    float2 local : TEXCOORD0;
    float2 world : TEXCOORD1;
    float4 meta0 : TEXCOORD2; // size, alpha, kind, seed
    float2 meta1 : TEXCOORD3; // rot, occ
};

FlakeOut flakeV(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    Flake f = g_flakes[iid];
    float size = f.a.z;
    float kind = f.b.y;
    FlakeOut o;
    if (kind > 6.5 && kind < 8.5) {
        float2 v = f.c.xy;
        float sp = length(v);
        float2 d = sp > 1.0 ? v / sp : float2(0.0, 1.0);
        float2 q = quadV[vid];
        float W = 1.4;
        float2 off = d * (q.y * size * 0.5) + float2(-d.y, d.x) * (q.x * W);
        o.world = f.a.xy + off;
        o.pos = float4(toNDC(o.world), 0.0, 1.0);
        o.local = float2(q.x * W, q.y);
        o.meta0 = float4(size, f.a.w, kind, f.b.z);
        o.meta1 = float2(f.b.x, f.c.z);
        return o;
    }
    float ext = kind < 0.5 ? size * 1.5 + 1.0 : (kind < 1.5 ? size * 0.62 + 1.0 : size * 0.85 + 1.0);
    float2 off = quadV[vid] * ext;
    o.world = f.a.xy + off;
    o.pos = float4(toNDC(o.world), 0.0, 1.0);
    o.local = off;
    o.meta0 = float4(size, f.a.w, kind, f.b.z);
    o.meta1 = float2(f.b.x, f.c.z);
    return o;
}

float4 flakeF(FlakeOut inp) : SV_Target {
    float size = inp.meta0.x;
    float alpha = inp.meta0.y;
    float kind = inp.meta0.z;
    float seed = inp.meta0.w;
    float rot = inp.meta1.x;
    float occ = inp.meta1.y;

    if (occ > 0.5 && occluded(inp.world, u_occN)) discard;
    float aa = 0.8 / max(u_scale, 1.0);

    if (kind > 6.5 && kind < 8.5) {
        float line_a = 1.0 - smoothstep(0.3, 0.3 + aa * 1.6, abs(inp.local.x));
        float t = inp.local.y * 0.5 + 0.5;
        float a = line_a * lerp(0.1, 1.0, t * t) * (1.0 - smoothstep(0.9, 1.0, t));
        return float4(float3(0.84, 0.90, 1.0) * a, a) * alpha;
    }

    float d = length(inp.local);
    float3 snow = float3(0.965, 0.975, 1.0);
    if (kind < 0.5) {
        float r = size * 0.5;
        float core = 1.0 - smoothstep(r * 0.3, r + aa, d);
        float halo = (1.0 - smoothstep(r * 0.8, r * 1.5 + 0.8, d)) * 0.2;
        float a = core + halo * (1.0 - core);
        return float4(snow * core, a) * alpha;
    }
    if (kind < 1.5) {
        float R = size * 0.5;
        float2 p = rot2(inp.local, rot);
        float ang = atan2(p.y, p.x);
        float len = length(p);
        float sector = PI / 3.0;
        ang = fmod(ang + 4.0 * PI, sector);
        if (ang > sector * 0.5) ang = sector - ang;
        float2 q = float2(cos(ang), sin(ang)) * len;
        float th = max(R * 0.075, 0.42);
        float hh;
        float dist = sdSeg(q, float2(0.0, 0.0), float2(R, 0.0), hh) - th * (1.0 - 0.45 * hh);
        for (int k = 0; k < 3; k++) {
            float bp = (0.3 + 0.2 * k + 0.07 * frac(seed * (7.0 + k * 3.1))) * R;
            float bl = R * (0.44 - 0.11 * k) * (0.55 + 0.6 * frac(seed * (13.0 + k * 5.7)));
            float2 a0 = float2(bp, 0.0);
            float db = sdSeg(q, a0, a0 + float2(0.5, 0.8660254) * bl, hh) - th * 0.78 * (1.0 - 0.4 * hh);
            dist = min(dist, db);
        }
        float hexR = R * (0.12 + 0.12 * frac(seed * 31.0));
        dist = min(dist, len - hexR);
        float cv = cover(dist, aa * 1.1);
        float glint = pow(saturate(cos(rot * 2.7 + seed * 40.0)), 18.0) * 0.6;
        float halo = (1.0 - smoothstep(0.0, R * 0.35 + 1.0, dist)) * 0.16;
        float a = cv + halo * (1.0 - cv);
        float3 col = saturate(snow * (0.93 + 0.07 * (1.0 - len / max(R, 0.1))) + glint);
        return float4(col * cv, a) * alpha;
    }
    if (kind > 2.5) {
        float R = size * 0.5;
        float2 q = rot2(inp.local, rot);
        float flip = cos(rot * 1.7 + seed * 6.0);
        float sq = max(abs(flip), 0.18);
        float shade = 0.62 + 0.38 * abs(flip) * (flip > 0.0 ? 1.0 : 0.8);
        float3 col;
        float dist;
        int k = int(kind + 0.5);
        if (k == 3) {
            dist = sdBox(q / float2(sq, 1.0), float2(R, R * 0.6), R * 0.12) * sq;
            col = seed > 0.88 ? float3(0.96, 0.74, 0.3) : lerp(float3(0.7, 0.06, 0.05), float3(0.95, 0.15, 0.1), frac(seed * 7.0));
            if (seed < 0.0) col = float3(0.42, 0.72, 0.28);
        } else if (k == 4) {
            float2 pq = q / float2(1.0, sq);
            float body = length(pq / float2(1.0, 0.64)) - R;
            float notch = length(pq - float2(R * 1.05, 0.0)) - R * 0.26;
            dist = max(body, -notch) * min(1.0, sq + 0.3);
            col = lerp(float3(0.97, 0.66, 0.78), float3(1.0, 0.93, 0.95), saturate(pq.x / max(R, 0.1) * 0.6 + 0.5));
        } else if (k == 6) {
            float2 pq = q / float2(1.0, sq);
            float a = atan2(pq.y, pq.x);
            float rr = R * (0.5 + 0.5 * pow(abs(cos(a * 2.0)), 0.7));
            dist = (length(pq) - rr) * min(1.0, sq + 0.3);
            col = lerp(float3(1.0, 0.84, 0.42), float3(0.98, 0.6, 0.2), frac(seed * 3.7));
            col = lerp(col * 0.82, col, smoothstep(R * 0.15, R * 0.5, length(pq)));
        } else {
            float2 pq = q / float2(1.0, sq);
            bool gk = frac(seed * 11.3) < 0.3;
            float vein;
            dist = (gk ? ginkgoSD(pq, R * 0.85, seed, vein) : momijiSD(pq, R, seed, vein)) * min(1.0, sq + 0.3);
            col = leafColor(pq, max(R, 0.1), seed, gk);
            col *= 1.0 - 0.2 * (1.0 - smoothstep(0.0, 0.25 + R * 0.03, vein));
        }
        float cv = cover(dist, aa);
        return float4(col * shade * cv, cv) * alpha;
    }
    float r = size * 0.5;
    float2 q = inp.local * float2(1.0, 0.78);
    float dq = length(q);
    float a = exp(-dq * dq / max(r * r * 0.32, 0.01)) * alpha;
    return float4(snow * a, a * 0.9);
}

// ---------------------------------------------------------------- piles
struct PileOut {
    float4 pos : SV_Position;
    float2 world : TEXCOORD0;
    nointerpolation uint sid : TEXCOORD1;
};

PileOut pileV(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    Pile P = g_piles[iid];
    float x0 = P.p0.x, y = P.p0.y, n = P.p0.z, cap = P.p1.y, r = P.p1.x;
    float2 lo = float2(x0 - 4.0, y - cap - 10.0);
    float2 hi = float2(x0 + n + 4.0, y + r + 8.0);
    float2 t = quadV[vid] * 0.5 + 0.5;
    PileOut o;
    o.world = lerp(lo, hi, t);
    o.pos = float4(toNDC(o.world), 0.0, 1.0);
    o.sid = iid;
    return o;
}

float hAt(int off, float n, float x) {
    float xc = clamp(x, 0.0, n - 1.0);
    float i0 = floor(xc);
    float f = xc - i0;
    return lerp(g_heights[off + int(i0)], g_heights[off + int(min(i0 + 1.0, n - 1.0))], f);
}

float baseAt(float x, float n, float r) {
    if (r <= 0.0) return 0.0;
    float d = clamp(min(x, n - 1.0 - x), 0.0, r);
    float k = r - d;
    return r - sqrt(max(r * r - k * k, 0.0));
}

float3 petalHeap(float2 wp, float seed) {
    float2 cs = float2(4.0, 2.8);
    float2 base = floor(wp / cs);
    float best = -1.0;
    float3 col = float3(0.86, 0.60, 0.68);
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            float2 c = base + float2(i, j);
            float h = hash21(c + seed * 13.0);
            float h2 = hash21(c * 1.7 + 4.1);
            float h3 = hash21(c * 2.3 + 9.7);
            float2 ctr = (c + 0.5 + (float2(h, h2) - 0.5) * 0.9) * cs;
            float2 q = rot2(wp - ctr, h3 * 6.2831853);
            float d = (length(q / float2(2.7, 1.75)) - 1.0) * 1.75;
            d = max(d, -(length(q - float2(2.85, 0.0)) - 0.6));
            float layer = frac(h3 * 7.1 + h * 3.3);
            if (d < 0.0 && layer > best) {
                best = layer;
                float t = saturate(q.x / 2.7 * 0.5 + 0.5);
                float3 pc = lerp(float3(0.94, 0.6, 0.72), float3(1.0, 0.92, 0.94), t);
                pc = lerp(pc, float3(1.0, 0.97, 0.98), h2 * 0.35);
                pc *= 1.0 - 0.2 * smoothstep(-0.6, 0.0, d);
                col = pc;
            }
        }
    }
    return col;
}

float4 leafHeap(float2 wp, int off, float n, float r, float x0, float y, float seed) {
    float2 cs = float2(4.6, 2.0);
    float2 base = floor(wp / cs);
    float best = -1.0;
    float4 res = float4(0.0, 0.0, 0.0, 0.0);
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            float2 c = base + float2(i, j);
            float h = hash21(c + seed * 13.0);
            float h2 = hash21(c * 1.7 + 4.1);
            float h3 = hash21(c * 2.3 + 9.7);
            float2 ctr = (c + 0.5 + (float2(h, h2) - 0.5) * 0.9) * cs;
            float cx = ctr.x - x0;
            if (cx < 0.0 || cx > n - 1.0) continue;
            float hc = hAt(off, n, cx);
            if (hc < 0.35) continue;
            float bc = y + baseAt(cx, n, r);
            if (ctr.y < bc - hc - 0.6 || ctr.y > bc + 0.4) continue;
            float layer = frac(h3 * 7.1 + h * 3.3);
            if (layer <= best) continue;
            float R = 3.6 + 1.3 * h2;
            float2 q = rot2((wp - ctr) / float2(1.0, 0.6), h3 * 6.2831853);
            bool gk = frac(h * 11.3) < 0.3;
            float vein;
            float d = (gk ? ginkgoSD(q, R * 0.85, h, vein) : momijiSD(q, R, h, vein)) * 0.6;
            if (d > 0.35) continue;
            best = layer;
            float3 col = leafColor(q, R, h, gk);
            col *= 1.0 - 0.22 * (1.0 - smoothstep(0.0, 0.3, vein));
            float depth = saturate((ctr.y - (bc - hc)) / max(hc, 1.0));
            col *= lerp(1.04, 0.58, depth) * (0.88 + 0.16 * h2);
            col *= 1.0 - 0.25 * smoothstep(-0.5, 0.0, d);
            res = float4(col, saturate(0.5 - d / 0.7));
        }
    }
    return res;
}

float4 pileF(PileOut inp) : SV_Target {
    Pile P = g_piles[inp.sid];
    float x0 = P.p0.x, y = P.p0.y, n = P.p0.z;
    int off = int(P.p0.w + 0.5);
    float r = P.p1.x;
    int rank = int(P.p1.z + 0.5);
    float seed = P.p2.z;
    float alpha = P.p2.x;
    float aa = 0.75 / max(u_scale, 1.0);
    float x = inp.world.x - x0;
    float py = inp.world.y;
    if (x < -0.5 || x > n - 0.5) discard;
    if (occluded(inp.world, rank)) discard;

    float hx = hAt(off, n, x);
    float b = y + baseAt(x, n, r);
    float fluff = (vnoise(float2(x * 0.3 + seed * 17.0, seed)) - 0.5) * 0.9 + (vnoise(float2(x * 1.1, seed * 3.0)) - 0.5) * 0.4;
    float hh = hx + fluff * saturate(hx / 3.0);
    float top = b - hh;

    float kind = P.p1.w;
    float lip = 0.4;
    if (kind < 1.5) {
        float edge = saturate(min(x, n - x) / max(r * 1.1, 4.0));
        float dn = vnoise(float2(x * 0.16 + seed * 5.0, seed * 1.3));
        float dn2 = vnoise(float2(x * 0.55 + seed, 2.7));
        lip += saturate(hx / 5.0) * edge * (0.5 + 2.1 * dn * dn + 0.5 * dn2);
    }
    float bot = b + lip;
    float inside = smoothstep(-aa, aa, py - top) * (1.0 - smoothstep(bot - aa, bot + aa, py));
    inside *= smoothstep(0.1, 0.5, hh);
    float sh = 0.0;
    if (py > b) sh = 0.26 * exp(-max(py - bot, 0.0) / 1.8) * saturate(hx / 2.5);

    float hl = hAt(off, n, x - 2.0);
    float hr = hAt(off, n, x + 2.0);
    float slope = (hr - hl) * 0.25;
    float v = saturate((py - top) / max(hh + lip, 0.8));
    float3 col = lerp(float3(0.99, 0.993, 1.0), float3(0.70, 0.78, 0.92), smoothstep(0.05, 1.0, v) * 0.6);
    col *= lerp(0.9, 1.04, saturate(0.55 + slope * 1.2));
    col += 0.05 * (1.0 - smoothstep(0.0, 1.3, py - top));
    col += (hash21(floor(inp.world * u_scale)) - 0.5) * 0.04;
    col += (vnoise(inp.world * float2(0.7, 1.4) + seed) - 0.5) * 0.05;
    float2 g = floor(inp.world / 1.5);
    float hs = hash21(g + seed);
    int mat = int(P.p2.w + 0.5);
    if (mat == 0 && hs > 0.972 && v < 0.65) {
        float tw = pow(saturate(sin(u_time * 2.1 + hs * 90.0)), 14.0);
        float2 fc = frac(inp.world / 1.5) - 0.5;
        col += tw * saturate(1.0 - length(fc) * 2.6) * 1.1;
    }
    if (mat > 0 && mat != 3) {
        float2 cs = mat == 1 ? float2(2.6, 1.3) : float2(2.2, 1.6);
        float2 w = inp.world / cs;
        w.x += floor(w.y) * 0.5;
        float2 cell = floor(w);
        float2 f = frac(w) - 0.5;
        float h = hash21(cell + seed * 13.0);
        float h2 = hash21(cell * 1.7 + 4.1);
        float3 c;
        if (mat == 1) {
            c = h < 0.12 ? float3(0.96, 0.74, 0.3) : lerp(float3(0.62, 0.05, 0.05), float3(0.92, 0.14, 0.1), h2);
        } else {
            c = petalHeap(inp.world, seed);
        }
        float edge = smoothstep(0.32, 0.5, max(abs(f.x), abs(f.y) * 1.2));
        if (mat != 2) c *= 1.0 - 0.28 * edge;
        c *= lerp(1.05, 0.62, smoothstep(0.1, 1.0, v));
        c *= lerp(0.9, 1.06, saturate(0.55 + slope * 1.2));
        col = c;
    }
    if (mat == 3) {
        float4 L = leafHeap(inp.world, off, n, r, x0, y, seed);
        float la = L.a * alpha * (1.0 - smoothstep(b + 0.6, b + 1.4, py));
        float ls = sh * (1.0 - la) * alpha;
        return float4(L.rgb * la, la + ls);
    }
    float a = inside * alpha;
    float sa = sh * (1.0 - inside) * alpha;
    return float4(col * a, a + sa);
}
