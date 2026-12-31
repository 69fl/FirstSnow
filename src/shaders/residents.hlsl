cbuffer Uniforms : register(b0) {
    float2 u_origin;
    float2 u_size;
    float u_time;
    float u_scale;
    int u_occN;
    int u_pad;
};

struct Figure {
    float4 f[8];
};

StructuredBuffer<Figure> g_figs : register(t0);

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

float3 coalLit(float2 d) {
    float3 n = float3(d.x, d.y, sqrt(max(1.0 - dot(d, d), 0.0)));
    float s = pow(saturate(dot(n, normalize(float3(-0.5, 0.6, 0.62)))), 24.0);
    return float3(0.075, 0.075, 0.09) + s * 0.75;
}

float3 clayLit(float3 base, float2 d) {
    float r2 = dot(d, d);
    float3 n = float3(d.x, d.y, sqrt(max(1.0 - r2, 0.0)));
    float3 L = normalize(float3(-0.55, 0.62, 0.56));
    float ndl = dot(n, L);
    float wrap = saturate((ndl + 0.5) / 1.5);
    float3 col = base * lerp(0.6, 1.07, pow(wrap, 0.85));
    col += base * float3(0.09, 0.05, 0.02) * saturate(-n.y);
    float rim = pow(saturate(1.0 - n.z), 3.0);
    col = lerp(col, col * 1.18 + 0.03, rim * 0.22);
    float spec = pow(saturate(dot(reflect(-L, n), float3(0.0, 0.0, 1.0))), 20.0) * 0.1;
    return col + spec;
}

float sdTaper(float2 p, float y0, float y1, float w0, float w1, float r) {
    float t = saturate((p.y - y0) / (y1 - y0));
    float w = lerp(w0, w1, t);
    float2 q = float2(abs(p.x) - w + r, max(y0 - p.y, p.y - y1) + r);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float flowerSD(float2 q, float r, float rot) {
    float a = atan2(q.y, q.x) + rot;
    return length(q) - r * (0.58 + 0.42 * abs(cos(a * 2.5)));
}

float sminK(float a, float b, float k) {
    float h = saturate(0.5 + 0.5 * (b - a) / k);
    return lerp(b, a, h) - k * h * (1.0 - h);
}

float furEdge(float2 q, float r, float bumps, float amp) {
    float a = atan2(q.y, q.x);
    return length(q) - (r + amp * (0.5 + 0.5 * cos(a * bumps)));
}

float3 knit(float3 base, float2 q, float ribs) {
    float rib = 0.5 + 0.5 * sin(q.x * ribs);
    return base * (0.86 + 0.16 * rib) + (vnoise(q * 3.0) - 0.5) * 0.05;
}

// ---------------------------------------------------------------- Yukata kid (species 1)
static const float3 yuBase[6] = {
    float3(0.13, 0.18, 0.38), float3(0.95, 0.94, 0.9), float3(0.96, 0.66, 0.7),
    float3(0.12, 0.14, 0.26), float3(0.58, 0.8, 0.7), float3(0.78, 0.16, 0.2)
};
static const float3 yuMotif[6] = {
    float3(0.96, 0.95, 0.92), float3(0.22, 0.33, 0.66), float3(0.86, 0.24, 0.36),
    float3(0.36, 0.43, 0.6), float3(0.97, 0.97, 0.94), float3(0.98, 0.9, 0.86)
};
static const float3 yuObi[6] = {
    float3(0.98, 0.76, 0.22), float3(0.84, 0.18, 0.24), float3(0.46, 0.32, 0.62),
    float3(0.74, 0.7, 0.62), float3(0.96, 0.5, 0.2), float3(0.98, 0.84, 0.42)
};
static const int yuKind[6] = { 0, 0, 0, 1, 2, 0 };

float3 yukataCloth(int pal, float2 mp, float2 shade, float seed) {
    float3 base = yuBase[pal];
    float3 col = base;
    int kind = yuKind[pal];
    if (kind == 0) {
        float2 g = mp / 6.2;
        float row = floor(g.y);
        g.x += fmod(abs(row), 2.0) * 0.5;
        float2 cell = floor(g);
        float2 f = (frac(g) - 0.5) * 6.2;
        float h = hash21(cell + float(pal) * 7.0 + seed);
        float d = flowerSD(f + float2(h - 0.5, 0.0) * 1.2, 1.75 + h * 0.5, h * 6.28);
        float fm = saturate(0.5 - d / 0.35);
        col = lerp(col, yuMotif[pal], fm);
        col = lerp(col, lerp(yuMotif[pal], float3(0.98, 0.86, 0.5), 0.5), saturate(0.5 - (length(f + float2(h - 0.5, 0.0) * 1.2) - 0.45) / 0.3));
    } else if (kind == 1) {
        float s = abs(frac(mp.x / 2.3) - 0.5) * 2.3;
        col = lerp(col, yuMotif[pal], saturate(0.5 - (s - 0.32) / 0.25) * 0.85);
    } else {
        float2 g = mp / 3.6;
        g.x += fmod(abs(floor(g.y)), 2.0) * 0.5;
        float d = length((frac(g) - 0.5) * 3.6) - 0.62;
        col = lerp(col, yuMotif[pal], saturate(0.5 - d / 0.3));
    }
    col *= 0.95 + 0.05 * sin(mp.x * 1.4 + seed);
    return clayLit(col, shade);
}

void kidHair(inout float4 acc, float2 p, float2 ch, float hr, float facing, int style, float aa, bool back) {
    float3 hairC = float3(0.085, 0.07, 0.075);
    float fs = facing >= 0.0 ? 1.0 : -1.0;
    if (back) {
        if (style == 3) {
            float2 tq = rot2(p - (ch + float2(-fs * hr * (0.55 + 0.4 * abs(facing)), hr * 0.05)), fs * 0.5);
            float d = length(tq / float2(hr * 0.42, hr * 0.7)) - 1.0;
            over(acc, hairC * 1.1, cover(d * hr * 0.42, aa));
        }
        return;
    }
    float2 fc = ch + float2(facing * hr * 0.42, -hr * 0.1);
    float cap = length(p - (ch + float2(-facing * hr * 0.04, hr * 0.1))) - hr * 1.07;
    float d;
    if (style == 2 || style == 4) {
        float jag = hr * 0.1 * abs(sin((p.x - ch.x) * 1.6));
        d = max(cap, (ch.y + hr * 0.2 - jag) - p.y);
        float side = max(cap, max(abs(p.x - fc.x) - hr * 0.62, (ch.y - hr * 0.05) - p.y));
        d = min(d, max(side, -(abs(p.x - fc.x) - hr * 0.7)));
    } else {
        float face = sdBox(p - (fc + float2(0.0, -hr * 0.22)), float2(hr * 0.6, hr * 0.56), hr * 0.18);
        d = max(cap, -face);
        float cut = style == 3 ? ch.y - hr * 0.15 : ch.y - hr * 0.5;
        d = max(d, cut - p.y);
    }
    if (style == 1) {
        for (int s = -1; s <= 1; s += 2) d = min(d, length(p - (ch + float2(s * hr * 0.56, hr * 0.86))) - hr * 0.38);
    }
    float2 hq = (p - ch) / (hr * 1.07);
    float sheen = exp(-pow((length(hq + float2(0.1, -0.05)) - 0.72) / 0.09, 2.0)) * saturate(0.4 - hq.x * 0.6 + hq.y * 0.5);
    float3 hc = clayLit(hairC, saturate(length(hq)) * normalize(hq + 1e-4) * 0.9) + sheen * 0.16;
    over(acc, hc, cover(d, aa));
    if (style == 3) {
        float2 kp = p - (ch + float2(fs * hr * 0.55, hr * 0.72));
        float fd = flowerSD(kp, hr * 0.3, 0.3);
        over(acc, clayLit(float3(0.98, 0.56, 0.68), kp / (hr * 0.32)), cover(fd, aa));
        over(acc, float3(1.0, 0.9, 0.55), cover(length(kp) - hr * 0.08, aa));
    }
    if (style == 4) {
        float2 mp = rot2(p - (ch + float2(-fs * hr * 0.78, hr * 0.42)), -fs * 0.5);
        float md = (length(mp / float2(hr * 0.42, hr * 0.5)) - 1.0) * hr * 0.42;
        for (int s = -1; s <= 1; s += 2) {
            float2 e = mp - float2(s * hr * 0.26, hr * 0.42);
            md = min(md, max(length(e) - hr * 0.16, -e.y));
        }
        over(acc, clayLit(float3(0.97, 0.96, 0.93), mp / (hr * 0.5)), cover(md, aa));
        for (int s2 = -1; s2 <= 1; s2 += 2) {
            float2 e = rot2(mp - float2(s2 * hr * 0.17, hr * 0.06), s2 * 0.5);
            over(acc, float3(0.86, 0.14, 0.14), cover(length(e / float2(1.0, 0.35)) - hr * 0.12, aa));
        }
        over(acc, float3(0.1, 0.08, 0.08), cover(length(mp - float2(0.0, -hr * 0.28)) - hr * 0.06, aa));
    }
}

void kidSleeve(inout float4 acc, float2 p, float2 sh, float ang, float s, float L, int pal, float seed, float aa, out float2 hand) {
    float a = ang - 0.6;
    float2 dir = float2(s * cos(a), sin(a));
    float hb;
    float arm = sdSeg(p, sh, sh + dir * L * 0.8, hb) - 2.2;
    float2 mid = sh + dir * L * 0.5;
    float2 pq = p - (mid + float2(0.0, -2.6));
    float pouch = sdBox(pq, float2(2.3, 2.5), 1.6);
    float d = min(arm, pouch);
    float2 sp = float2((p.x - sh.x) / 3.0, (p.y - mid.y) / 6.0);
    over(acc, yukataCloth(pal, p + float2(s * 9.0, 0.0), clamp(sp, -0.9, 0.9), seed), cover(d, aa));
    hand = sh + dir * L;
    float hd = length(p - hand) - 1.45;
    over(acc, clayLit(float3(0.99, 0.84, 0.73), (p - hand) / 1.45), cover(hd, aa));
}

void uchiwa(inout float4 acc, float2 p, float2 hand, float ang, int pal, float aa) {
    float2 dir = float2(sin(ang), cos(ang));
    float hb;
    float hdl = sdSeg(p, hand - dir * 0.6, hand + dir * 3.4, hb) - 0.42;
    over(acc, float3(0.72, 0.56, 0.36), cover(hdl, aa));
    float2 c = hand + dir * 7.0;
    float2 q = rot2(p - c, ang);
    float face = length(q / float2(4.1, 3.7)) - 1.0;
    float fd = face * 3.7;
    float3 paper = float3(0.97, 0.95, 0.9);
    float rib = abs(frac(atan2(q.y + 3.7, q.x) * 5.0) - 0.5);
    paper *= 0.95 + 0.05 * smoothstep(0.1, 0.0, rib);
    float3 ink = pal % 2 == 0 ? float3(0.88, 0.22, 0.16) : float3(0.18, 0.32, 0.66);
    float2 g = q - float2(-0.6, 0.2);
    float fish = length(g / float2(1.6, 1.0)) - 1.0;
    float tail = length((g - float2(1.9, 0.0)) / float2(0.8, 1.1)) - 1.0;
    float paint = min(fish, max(tail, -(g.x - 1.3)));
    paper = lerp(paper, ink, saturate(0.5 - paint * 1.4 / 0.6));
    over(acc, clayLit(paper, q / float2(4.6, 4.2) * 0.6), cover(fd, aa));
    over(acc, float3(0.32, 0.26, 0.2), cover(abs(fd) - 0.28, aa) * 0.6);
}

float4 drawKid(Figure F, float2 p, float aa, float time) {
    float facing = F.f[1].x, sy = F.f[1].y, headDx = F.f[1].w;
    float headDy = F.f[2].x, armA = F.f[2].y, armB = F.f[2].z, blink = F.f[2].w;
    float2 look = F.f[3].xy;
    float side = F.f[3].w;
    int style = int(F.f[4].x + 0.5);
    int pal = clamp(int(F.f[4].z + 0.5), 0, 5);
    float seed = F.f[5].x, fanAng = F.f[5].y, squint = F.f[5].z, wake = F.f[5].w;
    float bodyR = F.f[6].x, hr = F.f[6].y;
    float mouth = F.f[6].w;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);

    float shoulderY = bodyR * 2.0 * sy;
    float wb = bodyR * 0.8, wt = bodyR * 0.6;
    float obiC = bodyR * 1.18 * sy, obiH = bodyR * 0.2;
    float2 ch = float2(headDx, shoulderY + hr * 0.8 + headDy);
    float L = bodyR * 0.95;

    for (int s = -1; s <= 1; s += 2) {
        float2 g = p - float2(s * 2.4 + facing * 1.4, 0.55);
        over(acc, clayLit(float3(0.58, 0.4, 0.25), g / float2(1.9, 1.2)), cover(sdBox(g, float2(1.8, 0.6), 0.35), aa));
    }
    float2 bowC = float2(-facing * wt * 0.9, obiC + 0.4);
    for (int s2 = -1; s2 <= 1; s2 += 2) {
        float2 b = rot2(p - bowC - float2(s2 * (wt * (1.0 - abs(facing) * 0.6) + 1.4), 0.6), s2 * 0.45);
        float d = length(b / float2(3.0, 2.2)) - 1.0;
        float3 oc = lerp(yuObi[pal] * 1.02, float3(1.0, 1.0, 1.0), 0.15);
        over(acc, clayLit(oc, clamp(b / float2(3.0, 2.2), -0.95, 0.95)), cover(d * 2.2, aa));
    }
    kidHair(acc, p, ch, hr, facing, style, aa, true);

    float2 shR = float2(wt * 0.95, shoulderY - 2.0), shL = float2(-wt * 0.95, shoulderY - 2.0);
    float2 handR = float2(0.0, 0.0), handL = float2(0.0, 0.0);
    bool rFar = facing < -0.35, lFar = facing > 0.35;
    bool fanR = side > 0.0;
    if (rFar) { kidSleeve(acc, p, shR, armA, 1.0, L, pal, seed, aa, handR); if (fanR) uchiwa(acc, p, handR, fanAng, pal, aa); }
    if (lFar) { kidSleeve(acc, p, shL, armB, -1.0, L, pal, seed, aa, handL); if (!fanR) uchiwa(acc, p, handL, fanAng, pal, aa); }

    float dRobe = sdTaper(p, 1.1, shoulderY, wb, wt, 2.2);
    if (dRobe < aa * 2.0) {
        float t = saturate((p.y - 1.1) / (shoulderY - 1.1));
        float halfW = lerp(wb, wt, t);
        float2 sh = float2(clamp(p.x / halfW, -0.97, 0.97), (t - 0.55) * 0.35);
        float3 col = yukataCloth(pal, p + float2(facing * 3.0, 0.0), sh, seed);
        float fx = facing * wt * 0.5;
        float vis = 1.0 - smoothstep(0.5, 0.9, abs(facing));
        float hb;
        float under = sdSeg(p, float2(-2.0 + fx, shoulderY + 0.4), float2(0.8 + fx, obiC + obiH), hb);
        float top = sdSeg(p, float2(2.0 + fx, shoulderY + 0.4), float2(-1.3 + fx, obiC + obiH), hb);
        float3 collar = lerp(yuBase[pal], yuMotif[pal], 0.15) * 0.8;
        col = lerp(col, float3(0.96, 0.95, 0.92), saturate(0.5 - (under - 1.25) / 0.4) * vis);
        col = lerp(col, collar, saturate(0.5 - (under - 0.65) / 0.4) * vis);
        col = lerp(col, float3(0.96, 0.95, 0.92), saturate(0.5 - (top - 1.25) / 0.4) * vis);
        col = lerp(col, collar, saturate(0.5 - (top - 0.65) / 0.4) * vis);
        float ob = abs(p.y - obiC) - obiH;
        float3 oc = clayLit(yuObi[pal], float2(sh.x, (p.y - obiC) / obiH * 0.4));
        oc *= 0.94 + 0.06 * step(0.5, frac((p.y - obiC) * 0.7));
        col = lerp(col, oc, saturate(0.5 - ob / 0.4));
        col = lerp(col, lerp(yuObi[(pal + 2) % 6], float3(0.9, 0.2, 0.3), 0.5), saturate(0.5 - (abs(p.y - obiC + 0.4) - 0.3) / 0.3));
        float ao = 1.0 - 0.18 * saturate(1.0 - (length(p - ch) - hr) / (hr * 0.5));
        over(acc, col * ao, cover(dRobe, aa));
    }

    over(acc, clayLit(float3(0.97, 0.8, 0.69), float2((p.x - ch.x) / 2.4, 0.0)), cover(sdBox(p - float2(ch.x * 0.6, shoulderY + 0.6), float2(2.0, 1.6), 0.8), aa));
    float headD = length(p - ch) - hr;
    if (headD < aa * 2.0) {
        float2 dh = (p - ch) / hr;
        over(acc, clayLit(float3(0.99, 0.85, 0.74), min(length(dh), 0.999) * normalize(dh + 1e-5)), cover(headD, aa));
    }
    if (wake > 0.05) {
        float2 fc = ch + float2(facing * hr * 0.42, -hr * 0.12) + look * 0.5;
        float sep = hr * 0.33 * (1.0 - 0.35 * abs(facing));
        float close = max(max(blink, squint), 1.0 - smoothstep(0.2, 0.7, wake));
        for (int i = -1; i <= 1; i += 2) {
            bool far = (facing > 0.0 && i < 0) || (facing < 0.0 && i > 0);
            float fa = far ? 1.0 - smoothstep(0.3, 0.6, abs(facing)) : 1.0;
            float2 bc = fc + float2(i * sep * 1.12, -hr * 0.26);
            over(acc, float3(0.98, 0.56, 0.56), cover(length((p - bc) / float2(1.35, 0.8)) - 1.0, aa * 0.8) * 0.4 * fa);
            float2 ec = fc + float2(i * sep, hr * 0.04);
            float er = 0.95;
            float2 ed = (p - ec) / float2(er * 0.9, max(er * 1.15 * (1.0 - close), 0.22));
            float dd = (length(ed) - 1.0) * er * max(1.0 - close, 0.25);
            over(acc, float3(0.13, 0.08, 0.07), cover(dd, aa) * fa);
            over(acc, float3(1.0, 1.0, 1.0), cover(length(p - ec - float2(-0.3, 0.35)) - 0.28, aa) * fa * (1.0 - close));
        }
        float2 mc = fc + float2(0.0, -hr * 0.36);
        if (mouth < -0.5) {
            float2 md = (p - mc) / float2(0.9, 1.1);
            over(acc, float3(0.55, 0.16, 0.18), cover((length(md) - 1.0) * 0.9, aa));
        } else {
            float hb;
            float2 q = p - mc;
            q.y -= 0.12 * q.x * q.x * mouth;
            over(acc, float3(0.42, 0.16, 0.14), cover(sdSeg(q, float2(-0.9, 0.0), float2(0.9, 0.0), hb) - 0.24, aa));
        }
    }
    kidHair(acc, p, ch, hr, facing, style, aa, false);
    if (!rFar) { kidSleeve(acc, p, shR, armA, 1.0, L, pal, seed, aa, handR); if (fanR) uchiwa(acc, p, handR, fanAng, pal, aa); }
    if (!lFar) { kidSleeve(acc, p, shL, armB, -1.0, L, pal, seed, aa, handL); if (!fanR) uchiwa(acc, p, handL, fanAng, pal, aa); }
    return acc;
}

// ---------------------------------------------------------------- Lion (species 2)
static const float3 lionMain[2] = { float3(0.84, 0.12, 0.1), float3(0.97, 0.72, 0.16) };
static const float3 lionFur[2] = { float3(0.98, 0.97, 0.94), float3(0.98, 0.97, 0.94) };
static const float3 lionAcc[2] = { float3(0.98, 0.78, 0.28), float3(0.16, 0.5, 0.36) };

void lionLeg(inout float4 acc, float2 p, float2 hip, float swing, float lift, float3 pants, float3 fur, float aa, float dark, float dangle) {
    float2 foot = float2(hip.x + swing, lerp(1.3 + lift, hip.y - 7.8, saturate(dangle)));
    float hb;
    float d = sdSeg(p, hip, foot + float2(0.0, 1.6), hb) - lerp(2.7, 2.2, hb);
    float2 n = float2((p.x - hip.x - swing * hb) / 2.6, 0.0);
    over(acc, clayLit(pants * dark, clamp(n, -0.95, 0.95)), cover(d, aa));
    float cuff = furEdge(p - (foot + float2(0.0, 2.4)), 2.5, 9.0, 0.5);
    over(acc, clayLit(fur * dark, (p - foot - float2(0.0, 2.4)) / 3.2), cover(cuff, aa));
    float shoe = length((p - foot - float2(0.6, 0.4)) / float2(2.6, 1.3)) - 1.0;
    over(acc, clayLit(float3(0.09, 0.08, 0.09), (p - foot) / 3.0) + 0.02, cover(shoe * 1.3, aa));
}

float4 drawLion(Figure F, float2 p, float aa, float time) {
    float facing = F.f[1].x, sy = F.f[1].y, headDx = F.f[1].w;
    float headDy = F.f[2].x, gait = F.f[2].y, rear = F.f[2].z, blink = F.f[2].w;
    float2 look = F.f[3].xy;
    float side = F.f[3].w;
    int pal = clamp(int(F.f[4].x + 0.5), 0, 1);
    float tail = F.f[5].y, squint = F.f[5].z, wake = F.f[5].w;
    float bodyR = F.f[6].x, hr = F.f[6].y, jaw = saturate(F.f[6].w);
    float3 M = lionMain[pal], FU = lionFur[pal], A = lionAcc[pal];
    float s = side;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float L = rear * 15.0;
    float2 pivot = float2(-s * 20.0, 9.0 * sy);
    float th = atan2(L, 22.0) * s;
    float2 hc = float2(headDx - s * L * 0.15, 2.0 * bodyR * sy + hr * 0.72 + headDy + L);
    float2 pb = rot2(p - pivot, -th) + pivot;
    float dangle = rear * 1.6;

    float sw = sin(gait), sw2 = sin(gait + 3.14159);
    lionLeg(acc, p, float2(s * 2.0 - s * 1.5 - s * L * 0.15, 9.0 * sy + L), sw2 * 2.6, max(sw2, 0.0) * 1.6, M, FU, aa, 0.78, dangle);
    lionLeg(acc, p, float2(-s * 20.0 - s * 1.5, 9.0 * sy), sw * 2.6, max(sw, 0.0) * 1.6, M, FU, aa, 0.78, 0.0);

    float2 tc = float2(-s * 31.0, 15.0 * sy + tail * 2.5);
    float td = furEdge(rot2(p - tc, tail * 0.6), 3.6, 8.0, 1.0);
    over(acc, clayLit(lerp(M, FU, 0.55), (p - tc) / 4.6), cover(td, aa));
    float2 bc = float2(-s * 15.5, 12.5 * sy);
    float2 br = float2(15.5, 8.6 * sy);
    float2 bq = (pb - bc) / br;
    float body = (length(bq) - 1.0) * min(br.x, br.y);
    body = max(body, 2.2 - pb.y);
    if (body < aa * 2.0) {
        float3 col = M;
        float2 g = (pb - bc) / float2(3.3, 2.7);
        g.x += fmod(abs(floor(g.y)), 2.0) * 0.5;
        float2 f = frac(g) - float2(0.5, 0.0);
        float arc = abs(length(f) - 0.5);
        col = lerp(col, A, (1.0 - smoothstep(0.05, 0.12, arc)) * step(0.0, f.y) * 0.9);
        col = clayLit(col, clamp(bq * float2(0.9, 1.0), -0.95, 0.95));
        float hem = abs(pb.y - (bc.y - br.y * sqrt(max(1.0 - bq.x * bq.x, 0.0))));
        col = lerp(col, clayLit(FU, float2(bq.x, -0.6)), (1.0 - smoothstep(1.0, 1.8, hem)) * step(pb.y, bc.y));
        over(acc, col, cover(body, aa));
    }
    for (int i = 0; i < 6; i++) {
        float u = (float(i) + 0.5) / 6.0;
        float xx = lerp(-0.85, 0.75, u);
        float2 c = bc + float2(-s * xx * br.x, br.y * sqrt(max(1.0 - xx * xx, 0.0)) + 0.6);
        over(acc, clayLit(i % 2 == 0 ? FU : A, (pb - c) / 2.0), cover(length(pb - c) - 1.9, aa));
    }
    lionLeg(acc, p, float2(s * 2.0 + s * 1.5 - s * L * 0.15, 9.0 * sy + L), sw * 2.6, max(sw, 0.0) * 1.6, M, FU, aa, 1.0, dangle);
    lionLeg(acc, p, float2(-s * 20.0 + s * 1.5, 9.0 * sy), sw2 * 2.6, max(sw2, 0.0) * 1.6, M, FU, aa, 1.0, 0.0);

    float mane = furEdge(p - hc, hr * 1.06, 15.0, 1.6);
    over(acc, clayLit(FU, clamp((p - hc) / (hr * 1.15), -0.95, 0.95)), cover(mane, aa));
    for (int e = -1; e <= 1; e += 2) {
        float2 ec = hc + float2(e * hr * 0.84 - facing * hr * 0.1, hr * 0.62);
        float ed = length((p - ec) / float2(3.0, 4.0)) - 1.0;
        over(acc, clayLit(M * 0.95, (p - ec) / 4.0), cover(ed * 3.0, aa));
        over(acc, clayLit(FU, (p - ec) / 3.0), cover((length((p - ec - float2(0.0, -0.6)) / float2(1.6, 2.4)) - 1.0) * 1.6, aa));
    }
    float headD = length(p - hc) - hr;
    if (headD < aa * 2.0) {
        float2 dh = (p - hc) / hr;
        float3 col = clayLit(M, min(length(dh), 0.999) * normalize(dh + 1e-5));
        float band = abs(length(p - hc - float2(facing * hr * 0.2, -hr * 0.55)) - hr * 1.05) - 1.1;
        col = lerp(col, clayLit(A, dh * 0.9), cover(band, aa) * step(hc.y + hr * 0.25, p.y));
        for (int c = -1; c <= 1; c += 2) {
            float2 cc = hc + float2(c * hr * 0.6 + facing * hr * 0.25, -hr * 0.12);
            col = lerp(col, A, cover(abs(length(p - cc) - 2.0) - 0.5, aa) * 0.85);
        }
        over(acc, col, cover(headD, aa));
    }
    float2 fc = hc + float2(facing * hr * 0.3, 0.0);
    float hb;
    float horn = sdSeg(p, hc + float2(facing * hr * 0.25, hr * 0.85), hc + float2(facing * hr * 0.32, hr * 1.22), hb) - lerp(2.0, 0.7, hb);
    over(acc, clayLit(A, float2((p.x - hc.x) / 3.0, 0.3)), cover(horn, aa));
    float2 mc = hc + float2(facing * hr * 0.27, hr * 0.56);
    float mirror = length(p - mc) - 2.3;
    over(acc, clayLit(A, (p - mc) / 2.9), cover(mirror - 0.6, aa));
    over(acc, lerp(float3(0.78, 0.86, 0.95), float3(1.0, 1.0, 1.0), saturate(0.6 - (p.x - mc.x) * 0.3 + (p.y - mc.y) * 0.3)), cover(mirror, aa));
    float close = max(max(blink, squint * 0.6), 1.0 - smoothstep(0.2, 0.7, wake));
    for (int i2 = -1; i2 <= 1; i2 += 2) {
        bool far = (facing > 0.0 && i2 < 0) || (facing < 0.0 && i2 > 0);
        float fa = far ? 1.0 - smoothstep(0.45, 0.85, abs(facing)) : 1.0;
        float2 ec = fc + float2(i2 * hr * 0.34 * (1.0 - 0.3 * abs(facing)), hr * 0.18);
        float er = 3.3;
        float ball = length(p - ec) - er;
        float4 eacc = float4(0.0, 0.0, 0.0, 0.0);
        over(eacc, clayLit(float3(0.98, 0.97, 0.94), (p - ec) / er), cover(ball, aa));
        float2 ic = ec + look * 1.1;
        over(eacc, float3(0.07, 0.06, 0.07), cover(length(p - ic) - 1.9, aa));
        over(eacc, float3(1.0, 1.0, 1.0), cover(length(p - ic - float2(-0.6, 0.7)) - 0.55, aa));
        float lidY = ec.y + er - close * er * 2.1;
        float lid = max(ball, lidY - p.y);
        over(eacc, clayLit(A, (p - ec) / er), cover(lid, aa));
        over(eacc, A * 0.6, cover(max(ball, abs(p.y - lidY) - 0.35), aa) * step(0.05, close));
        over(acc, eacc.a > 0.0 ? eacc.rgb / eacc.a : float3(0.0, 0.0, 0.0), eacc.a * fa);
        float lash = furEdge(p - (ec + float2(0.0, er * 0.95)), er * 0.95, 7.0, 0.7);
        lash = max(lash, -(p.y - ec.y - er * 0.55));
        over(acc, clayLit(FU, (p - ec) / (er * 1.4)), cover(lash, aa) * fa);
    }
    float2 jc = fc + float2(0.0, -hr * 0.5);
    float open = jaw * 4.2;
    float2 mq = (p - (jc + float2(0.0, -open * 0.45))) / float2(hr * 0.5, 0.9 + open * 0.55);
    float mouthD = (length(mq) - 1.0) * (0.9 + open * 0.55);
    over(acc, float3(0.45, 0.03, 0.05), cover(mouthD, aa) * step(0.02, jaw));
    float teeth = max(mouthD, (jc.y - 0.9) - p.y);
    over(acc, float3(0.98, 0.97, 0.92), cover(max(teeth, abs(frac((p.x - jc.x) / 1.6) - 0.5) * 1.6 - 0.62), aa) * step(0.02, jaw));
    float2 lj = jc + float2(0.0, -open - 2.2);
    float ljD = length((p - lj) / float2(hr * 0.52, 2.4)) - 1.0;
    over(acc, clayLit(M, (p - lj) / float2(hr * 0.6, 3.0)), cover(ljD * 2.4, aa));
    float beard = furEdge((p - (lj + float2(0.0, -1.6))) / float2(1.0, 0.6), hr * 0.5, 11.0, 1.0);
    beard = max(beard * 0.6, p.y - lj.y);
    over(acc, clayLit(FU, (p - lj) / float2(hr * 0.6, 3.4)), cover(beard, aa));
    float2 nc = fc + float2(0.0, -hr * 0.16);
    float nose = (length((p - nc) / float2(3.8, 2.3)) - 1.0) * 2.3;
    over(acc, clayLit(A, (p - nc) / float2(4.2, 2.8)), cover(nose, aa));
    for (int i3 = -1; i3 <= 1; i3 += 2) over(acc, float3(0.12, 0.04, 0.04), cover(length((p - nc - float2(i3 * 1.5, -0.6)) / float2(0.8, 0.5)) - 1.0, aa * 2.0));
    return acc;
}

// ---------------------------------------------------------------- Rabbit (species 3)
static const float3 rabbitFur[3] = {
    float3(0.97, 0.96, 0.95), float3(0.98, 0.92, 0.82), float3(0.86, 0.86, 0.88)
};

float4 drawRabbit(Figure F, float2 p, float aa, float time) {
    float facing = F.f[1].x, sy = F.f[1].y, headDx = F.f[1].w;
    float headDy = F.f[2].x, earA = F.f[2].y, earB = F.f[2].z, blink = F.f[2].w;
    float2 look = F.f[3].xy;
    float prop = F.f[3].z, side = F.f[3].w;
    int pal = clamp(int(F.f[4].x + 0.5), 0, 2);
    float propAng = F.f[5].y, squint = F.f[5].z, wake = F.f[5].w;
    float bodyR = F.f[6].x, hr = F.f[6].y, nose = F.f[6].w;
    float3 fur = rabbitFur[pal];
    float3 pink = float3(0.98, 0.7, 0.74);
    float s = side;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float2 hc = float2(headDx + facing * 1.5, 2.0 * bodyR * sy + hr * 0.72 + headDy);

    float2 tc = float2(-s * bodyR * 1.05, bodyR * 0.75 * sy);
    over(acc, clayLit(fur, (p - tc) / 3.2), cover(furEdge(p - tc, 2.6, 9.0, 0.5), aa));
    float2 bc = float2(-s * 1.2, bodyR * 0.92 * sy);
    float2 br = float2(bodyR * 1.12, bodyR * 0.98 * sy);
    float2 bq = (p - bc) / br;
    float body = (length(bq) - 1.0) * min(br.x, br.y);
    float2 cc = float2(s * 1.5, bodyR * 1.55 * sy);
    float chest = length((p - cc) / float2(bodyR * 0.72, bodyR * 0.7)) - 1.0;
    body = min(body, chest * bodyR * 0.7);
    if (body < aa * 2.0) {
        float3 col = clayLit(fur, clamp(bq, -0.95, 0.95));
        col = lerp(col, col * 1.04 + 0.02, saturate(1.0 - length((p - cc) / (bodyR * 0.7))) * 0.6);
        over(acc, col, cover(body, aa));
    }
    float2 fc0 = float2(s * 2.4, 1.4);
    over(acc, clayLit(fur * 0.97, (p - fc0) / float2(4.6, 2.0)), cover((length((p - fc0) / float2(4.4, 1.5)) - 1.0) * 1.5, aa));
    float px = s * (bodyR * 0.45 + 4.2);
    float gy = bodyR * 0.95 * sy + 1.0 + propAng * 8.0;
    if (prop > 1.5) {
        float hb;
        float st = sdSeg(p, float2(px, gy - 7.0), float2(px, gy + 21.0), hb) - lerp(1.35, 0.95, hb);
        st = min(st, length(p - float2(px, gy + 21.0)) - 1.25);
        over(acc, clayLit(float3(0.84, 0.66, 0.46), float2((p.x - px) / 1.3, 0.25)), cover(st, aa));
    }
    for (int e = -1; e <= 1; e += 2) {
        float ang = e > 0 ? earA : earB;
        float2 base = hc + float2(e * hr * 0.32 - facing * hr * 0.12, hr * 0.62);
        float2 dir = float2(sin(ang), cos(ang));
        float2 tip = base + dir * hr * 1.55;
        float hb;
        float d = sdSeg(p, base, tip, hb) - lerp(2.0, 2.4, sin(hb * 3.14159));
        float2 n = float2(dot(p - base, float2(-dir.y, dir.x)) / 2.4, 0.2);
        over(acc, clayLit(fur, clamp(n, -0.95, 0.95)), cover(d, aa));
        float inner = sdSeg(p, base + dir * 2.0, tip - dir * 1.2, hb) - lerp(0.7, 1.1, sin(hb * 3.14159));
        over(acc, pink * (0.9 + 0.1 * hb), cover(inner, aa) * (1.0 - smoothstep(0.5, 0.95, abs(facing)) * (e * facing < 0.0 ? 1.0 : 0.0)));
    }
    float headD = length((p - hc) / float2(1.08, 1.0)) - hr;
    if (headD < aa * 2.0) {
        float2 dh = (p - hc) / (hr * float2(1.08, 1.0));
        over(acc, clayLit(fur, min(length(dh), 0.999) * normalize(dh + 1e-5)), cover(headD, aa));
    }
    float2 fcn = hc + float2(facing * hr * 0.42, -hr * 0.08) + look * 0.45;
    float sep = hr * 0.36 * (1.0 - 0.35 * abs(facing));
    float close = max(max(blink, squint), 1.0 - smoothstep(0.2, 0.7, wake));
    for (int i = -1; i <= 1; i += 2) {
        bool far = (facing > 0.0 && i < 0) || (facing < 0.0 && i > 0);
        float fs = far ? 1.0 - 0.45 * abs(facing) : 1.0;
        float fa = far ? 1.0 - smoothstep(0.6, 0.7, abs(facing)) : 1.0;
        float2 ec = fcn + float2(i * sep, hr * 0.12);
        float2 ed = (p - ec) / float2(1.05 * fs, max(1.35 * (1.0 - close), 0.25));
        over(acc, float3(0.16, 0.07, 0.09), cover((length(ed) - 1.0) * max(1.0 - close, 0.25), aa) * fa);
        over(acc, float3(1.0, 1.0, 1.0), cover(length(p - ec - float2(-0.35, 0.45)) - 0.32, aa) * fa * (1.0 - close));
        float2 bc2 = fcn + float2(i * sep * 1.15, -hr * 0.28);
        over(acc, pink, cover(length((p - bc2) / float2(1.4, 0.8)) - 1.0, aa) * 0.45 * fa);
    }
    float2 nc = fcn + float2(0.0, -hr * 0.2 + nose * 0.55);
    over(acc, pink * 0.92, cover(length((p - nc) / float2(0.95, 0.65)) - 1.0, aa));
    float3 mcol = float3(0.5, 0.32, 0.34);
    float hb2;
    float2 m0 = nc + float2(0.0, -0.75);
    over(acc, mcol, cover(sdSeg(p, nc, m0, hb2) - 0.17, aa));
    for (int i2 = -1; i2 <= 1; i2 += 2) {
        float2 c0 = m0 + float2(i2 * 0.62, 0.05);
        over(acc, mcol, cover(max(abs(length(p - c0) - 0.62) - 0.17, p.y - c0.y), aa));
    }
    for (int i3 = -1; i3 <= 1; i3 += 2) {
        float2 pc;
        if (prop > 1.5) pc = float2(px - s * 0.2, gy + (i3 < 0 ? 0.0 : 2.7));
        else if (prop > 1.1) pc = float2(s * (bodyR * 0.45) + i3 * 3.7, bodyR * 0.75 * sy + 3.6);
        else pc = float2(s * (bodyR * 0.45) + i3 * 1.3, bodyR * 0.75 * sy + (prop > 0.5 ? 3.2 : 0.0));
        over(acc, clayLit(fur, (p - pc) / 2.0), cover(length((p - pc) / float2(1.5, 1.9)) - 1.0, aa));
    }
    return acc;
}

// ---------------------------------------------------------------- Mejiro (species 4)
float4 drawMejiro(Figure F, float2 p, float aa, float time) {
    float headDx = F.f[1].w;
    float headDy = F.f[2].x, flap = F.f[2].y, fly = saturate(F.f[2].z), blink = F.f[2].w;
    float peck = F.f[3].z, side = F.f[3].w;
    float tailWag = F.f[5].y, squint = F.f[5].z, wake = F.f[5].w;
    float bodyR = F.f[6].x, hr = F.f[6].y, beak = F.f[6].w;
    int pal = int(F.f[4].x + 0.5);
    p.x *= side >= 0.0 ? 1.0 : -1.0;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float3 green = pal == 1 ? float3(0.6, 0.68, 0.22) : float3(0.52, 0.64, 0.2);
    float3 olive = green * 0.74, dark = float3(0.26, 0.3, 0.14);
    float3 yellow = float3(0.99, 0.86, 0.28), belly = float3(0.95, 0.93, 0.86), flank = float3(0.84, 0.78, 0.68);
    float tilt = lerp(0.45, 0.1, fly) - peck * 0.4;
    float2 bc = float2(-0.3, lerp(2.4, 0.6, fly) + bodyR * 0.82);
    float2 q = rot2(p - bc, -tilt);
    if (fly < 0.5) {
        float hb;
        for (int i = 0; i < 2; i++) {
            float2 hip = bc + float2(0.7 - i * 1.6, -bodyR * 0.55);
            float2 foot = float2(hip.x + 0.5, 0.35);
            float leg = min(sdSeg(p, hip, foot, hb) - 0.3, sdSeg(p, foot - float2(0.9, 0.0), foot + float2(1.2, 0.0), hb) - 0.26);
            over(acc, float3(0.5, 0.42, 0.42) * (i == 0 ? 1.0 : 0.8), cover(leg, aa));
        }
    }
    float2 sh = float2(bodyR * 0.15, bodyR * 0.3);
    float w = 1.15 * sin(flap) + 0.15;
    if (fly > 0.5) {
        float wf = w * 0.85 + 0.12;
        float2 d = float2(-cos(wf), sin(wf));
        float along = dot(q - sh, d), across = dot(q - sh, float2(-d.y, d.x));
        float L = bodyR * 1.7;
        float wing = (length(float2((along - L * 0.5) / (L * 0.5), across / (bodyR * 0.34 * (1.1 - along / L * 0.6)))) - 1.0) * bodyR * 0.3;
        over(acc, dark * 1.15, cover(wing, aa));
    }
    {
        float hb;
        float2 t0 = float2(-bodyR * 0.85, -0.3), t1 = float2(-bodyR * 2.05, -bodyR * 0.42 + tailWag * 1.6);
        over(acc, dark * (0.95 + 0.15 * 0.5), cover(sdSeg(q, t0, t1, hb) - lerp(1.25, 0.95, hb), aa));
    }
    float2 bq = q / float2(bodyR * 1.18, bodyR * 0.86);
    float body = (length(bq) - 1.0) * bodyR * 0.86;
    if (body < aa * 2.0) {
        float3 col = green;
        float under = smoothstep(-0.05, -0.55, bq.y);
        col = lerp(col, lerp(flank, belly, smoothstep(-0.1, 0.5, bq.x)), under);
        float throat = smoothstep(0.25, 0.75, bq.x) * smoothstep(0.35, -0.25, bq.y);
        col = lerp(col, yellow, throat);
        over(acc, clayLit(col, clamp(bq * float2(0.8, 1.0), -0.95, 0.95)), cover(body, aa));
    }
    if (fly < 0.5) {
        float2 wq = rot2(q - float2(-bodyR * 0.3, bodyR * 0.14), 0.18) / float2(bodyR * 0.92, bodyR * 0.47);
        float wing = (length(wq) - 1.0) * bodyR * 0.47;
        float3 wc = lerp(olive, dark, smoothstep(-0.2, -0.9, wq.x));
        wc *= 0.92 + 0.12 * saturate(wq.y + 0.4);
        over(acc, wc, cover(wing, aa));
        float hb;
        over(acc, dark * 0.9, cover(sdSeg(q, float2(bodyR * 0.25, bodyR * 0.02), float2(-bodyR * 1.15, -bodyR * 0.18), hb) - 0.22, aa) * 0.5);
    } else {
        float2 d = float2(-cos(w), sin(w));
        float along = dot(q - sh, d), across = dot(q - sh, float2(-d.y, d.x));
        float L = bodyR * 1.85;
        float wing = (length(float2((along - L * 0.5) / (L * 0.5), across / (bodyR * 0.36 * (1.1 - along / L * 0.6)))) - 1.0) * bodyR * 0.32;
        over(acc, lerp(olive, dark, smoothstep(0.4, 0.95, along / L)), cover(wing, aa));
    }
    float2 hc = bc + rot2(float2(bodyR * 0.95, bodyR * 0.66), tilt * 0.6) + float2(headDx, headDy) + float2(1.6, -2.3) * peck;
    float hd = length(p - hc) - hr;
    if (hd < aa * 2.0) {
        float2 hq = (p - hc) / hr;
        float3 col = lerp(green, yellow, smoothstep(-0.05, -0.6, hq.y) * smoothstep(-0.4, 0.3, hq.x));
        over(acc, clayLit(col, clamp(hq, -0.95, 0.95)), cover(hd, aa));
    }
    {
        float hb;
        float2 b0 = hc + float2(hr * 0.82, -hr * 0.05);
        float up = sdSeg(p, b0, b0 + float2(2.1, -0.25), hb) - lerp(0.6, 0.12, hb);
        float lo = sdSeg(p, b0 - float2(0.0, 0.25), b0 + float2(1.8, -0.6 - beak * 0.9), hb) - lerp(0.45, 0.1, hb);
        over(acc, float3(0.22, 0.22, 0.26), cover(min(up, lo), aa));
    }
    float2 ec = hc + float2(hr * 0.2, hr * 0.14);
    float close = max(max(blink, squint), 1.0 - smoothstep(0.2, 0.7, wake));
    over(acc, float3(1.0, 1.0, 1.0), cover(abs(length(p - ec) - 1.05) - 0.42, aa));
    float2 ed = (p - ec) / float2(1.0, max(1.0 - close, 0.18));
    over(acc, float3(0.1, 0.08, 0.08), cover((length(ed) - 0.78) * max(1.0 - close, 0.18), aa));
    over(acc, float3(1.0, 1.0, 1.0), cover(length(p - ec - float2(0.25, 0.3)) - 0.24, aa) * (1.0 - close));
    return acc;
}

// ---------------------------------------------------------------- Frog (species 5)
float4 drawFrog(Figure F, float2 p, float aa, float time) {
    float fx = clamp(F.f[1].x, -0.8, 0.8), sy = F.f[1].y;
    float headDy = F.f[2].x, croak = F.f[2].y, tongue = F.f[2].z, blink = F.f[2].w;
    float2 look = F.f[3].xy;
    float air = F.f[5].y, squint = F.f[5].z, wake = F.f[5].w;
    float R = F.f[6].x;
    float2 tgt = F.f[6].zw;
    int pal = int(F.f[4].x + 0.5);
    float3 skin = pal == 1 ? float3(0.56, 0.78, 0.22) : float3(0.4, 0.74, 0.26);
    float3 deep = skin * float3(0.62, 0.7, 0.6);
    float3 belly = float3(0.96, 0.94, 0.8);
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float cx = fx * R * 0.32;
    for (int i = -1; i <= 1; i += 2) {
        if (air > 0.5) {
            float bk = -F.f[3].w;
            float hb;
            float2 hip = float2(i * R * 0.55, R * 0.45);
            float2 foot = float2(bk * R * 1.7 + i * R * 0.3, -R * 0.1 + i * R * 0.15);
            over(acc, clayLit(deep, float2(i * 0.5, 0.0)), cover(sdSeg(p, hip, foot, hb) - lerp(R * 0.3, R * 0.14, hb), aa));
            float ft = length((p - foot - float2(bk * R * 0.35, 0.0)) / float2(R * 0.42, R * 0.16)) - 1.0;
            over(acc, deep * 0.95, cover(ft * R * 0.16, aa));
        } else {
            float ft = length((p - float2(i * R * 1.2 + cx * 0.3, 0.75)) / float2(R * 0.46, 0.85)) - 1.0;
            over(acc, deep * 0.95, cover(ft * 0.85, aa));
            float2 tq = (p - float2(i * R * 0.98 + cx * 0.3, R * 0.42 * sy)) / float2(R * 0.5, R * 0.38);
            over(acc, clayLit(skin * 0.9, clamp(tq, -0.95, 0.95)), cover((length(tq) - 1.0) * R * 0.38, aa));
        }
    }
    float2 bc = float2(cx * 0.4, R * 0.62 * sy + (air > 0.5 ? R * 0.1 : 0.0));
    float2 br = float2(R * 1.12, R * 0.8 * sy);
    float2 bq = (p - bc) / br;
    float body = max((length(bq) - 1.0) * min(br.x, br.y), 0.3 - p.y);
    if (body < aa * 2.0) {
        float bel = smoothstep(-0.05, -0.55, bq.y) * (1.0 - smoothstep(0.55, 0.95, abs(bq.x - fx * 0.3)));
        over(acc, clayLit(lerp(skin, belly, bel), clamp(bq, -0.95, 0.95)), cover(body, aa));
    }
    if (croak > 0.02) {
        float2 tc = float2(cx, R * 0.36 * sy);
        float tr = R * (0.18 + 0.5 * croak);
        float2 tq = (p - tc) / tr;
        float3 tcol = lerp(float3(0.98, 0.96, 0.86), float3(0.9, 0.88, 0.72), saturate(length(tq)));
        tcol += 0.18 * (1.0 - smoothstep(0.0, 0.35, length(tq - float2(-0.35, 0.4))));
        over(acc, tcol, cover((length(tq) - 1.0) * tr, aa) * 0.96);
    }
    for (int i2 = -1; i2 <= 1; i2 += 2) {
        float hb;
        float2 sh = float2(cx + i2 * R * 0.5, R * 0.5);
        float2 hand = float2(cx + i2 * R * 0.62, 0.9);
        over(acc, clayLit(skin, float2(i2 * 0.4, 0.1)), cover(sdSeg(p, sh, hand, hb) - R * 0.15, aa));
        for (int t = -1; t <= 1; t++) over(acc, deep * 1.1, cover(length(p - hand - float2(t * 0.75 + i2 * 0.3, -0.35)) - 0.42, aa));
    }
    float close = max(max(blink, squint), 1.0 - smoothstep(0.2, 0.7, wake));
    for (int i3 = -1; i3 <= 1; i3 += 2) {
        bool far = (fx > 0.0 && i3 < 0) || (fx < 0.0 && i3 > 0);
        float fs = far ? 1.0 - 0.4 * abs(fx) : 1.0;
        float2 ec = float2(cx + i3 * R * 0.5 * (1.0 - 0.25 * abs(fx)), R * 1.22 * sy + headDy);
        float bulge = length((p - ec) / float2(fs, 1.0)) - R * 0.42;
        over(acc, clayLit(skin, clamp((p - ec) / (R * 0.42), -0.95, 0.95)), cover(bulge, aa));
        float er = R * 0.3;
        float2 eq = (p - ec - float2(0.0, R * 0.02)) / float2(fs, 1.0);
        float eye = length(eq) - er;
        over(acc, float3(0.82, 0.66, 0.24), cover(eye, aa));
        float2 pc = look * er * 0.22;
        over(acc, float3(0.06, 0.05, 0.05), cover(length((eq - pc) / float2(1.0, 0.86)) - er * 0.8, aa));
        over(acc, float3(1.0, 1.0, 1.0), cover(length(eq - pc - float2(-er * 0.3, er * 0.35)) - er * 0.22, aa));
        float lid = max(eye, (ec.y + er * (1.0 - 2.1 * close)) - p.y);
        over(acc, clayLit(skin, float2(0.0, 0.6)), cover(lid, aa) * step(0.02, close));
    }
    float2 mc = float2(cx, R * 0.98 * sy);
    float mw = R * 0.62;
    float k = (p.x - mc.x) / mw;
    float smile = max(abs(p.y - (mc.y - 0.12 * R * (1.0 - k * k))) - 0.32, abs(p.x - mc.x) - mw);
    over(acc, deep * 0.55, cover(smile, aa));
    for (int i4 = -1; i4 <= 1; i4 += 2) {
        over(acc, deep * 0.6, cover(length(p - float2(cx + i4 * R * 0.12, R * 1.12 * sy)) - 0.3, aa));
        over(acc, float3(0.98, 0.62, 0.6), cover(length((p - float2(cx + i4 * R * 0.66, R * 0.92 * sy)) / float2(1.4, 0.8)) - R * 0.12, aa) * 0.45);
    }
    if (tongue > 0.01) {
        float2 m0 = float2(cx, R * 0.9 * sy);
        float2 tip = lerp(m0, tgt, tongue);
        float hb;
        over(acc, float3(0.94, 0.44, 0.5), cover(sdSeg(p, m0, tip, hb) - 0.8, aa));
        over(acc, float3(0.96, 0.5, 0.56), cover(length(p - tip) - 1.5, aa));
    }
    return acc;
}

// ---------------------------------------------------------------- Squirrel (species 6)
static const float3 squirrelFur[2] = { float3(0.62, 0.36, 0.19), float3(0.52, 0.42, 0.34) };

float4 squirrelEar(float2 p, float2 base, float2 tip, float w, float3 col, float3 tuft, float aa) {
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float hb;
    over(acc, col, cover(sdSeg(p, base, tip, hb) - w * (1.0 - hb * 0.8), aa));
    float2 dir = normalize(tip - base);
    float2 tq = p - tip - dir * w * 0.35;
    float2 tq2 = float2(dot(tq, float2(dir.y, -dir.x)), dot(tq, dir));
    over(acc, tuft, cover(length(tq2 / float2(0.7, 1.4)) - w * 0.7, aa) * 0.92);
    return acc;
}

float4 drawSquirrel(Figure F, float2 p, float aa, float time) {
    float sy = F.f[1].y, headDx = F.f[1].w;
    float headDy = F.f[2].x, flick = F.f[2].y, up = saturate(F.f[2].z), blink = F.f[2].w;
    float2 look = F.f[3].xy;
    float stretch = F.f[3].z, s = F.f[3].w;
    int pal = clamp(int(F.f[4].x + 0.5), 0, 1);
    float hat = F.f[4].z;
    float seed = F.f[5].x, cheek = F.f[5].y, squint = F.f[5].z, wake = F.f[5].w;
    float R = F.f[6].x, Hr = F.f[6].y, prop = F.f[6].z, nib = F.f[6].w;
    float3 fur = squirrelFur[pal];
    float3 cream = float3(0.97, 0.93, 0.85);
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float hb;
    float2 hip = lerp(float2(-s * 0.55 * R, 0.6 * R), float2(-s * 0.22 * R, 0.6 * R * sy), up);
    float2 tc = lerp(float2(s * 0.12 * R, 0.95 * R), float2(s * 0.02 * R, 1.34 * R * sy), up);
    float2 tr = lerp(float2(0.95 * R * (1.0 + 0.22 * stretch), 0.56 * R), float2(0.52 * R, 0.84 * R * sy), up);
    float2 hc = lerp(float2(s * 1.08 * R, 1.3 * R), float2(s * 0.28 * R, 2.3 * R * sy), up) + float2(headDx, headDy);

    float2 b0 = hip + float2(-s * 0.45 * R, -0.1 * R);
    float2 b1 = b0 + lerp(float2(-s * 1.3 * R, 0.5 * R), float2(-s * 0.95 * R, 0.55 * R), up);
    float2 b2 = b0 + lerp(float2(-s * 1.9 * R, 1.6 * R), float2(-s * 0.3 * R, 2.3 * R), up);
    float2 b3 = b0 + lerp(float2(-s * 1.7 * R, 2.6 * R), float2(-s * 0.8 * R, 3.2 * R), up);
    float2 b4 = b0 + lerp(float2(-s * 0.95 * R, 2.8 * R), float2(-s * 0.05 * R, 3.4 * R), up);
    float st = saturate(stretch);
    b2 = lerp(b2, b0 + float2(-s * 2.3 * R, 0.9 * R), st);
    b3 = lerp(b3, b0 + float2(-s * 2.9 * R, 1.6 * R), st);
    b4 = lerp(b4, b0 + float2(-s * 2.8 * R, 2.3 * R), st);
    b3.x += s * flick * 0.45 * R;
    b4 += float2(s * flick * 0.85 * R, -abs(flick) * 0.25 * R);
    float td = 1e5;
    for (int i = 0; i <= 16; i++) {
        float t = float(i) / 16.0;
        float u = i <= 8 ? t * 2.0 : t * 2.0 - 1.0;
        float2 c = i <= 8 ? (1.0 - u) * (1.0 - u) * b0 + 2.0 * (1.0 - u) * u * b1 + u * u * b2
                          : (1.0 - u) * (1.0 - u) * b2 + 2.0 * (1.0 - u) * u * b3 + u * u * b4;
        float r = R * (0.2 + 0.46 * sin(min(t * 1.5, 1.0) * 1.5708) - 0.1 * t);
        td = sminK(td, length(p - c) - r, 0.18 * R);
    }
    float fl = (vnoise(p * (2.2 / R) + seed) - 0.5) * 0.32 * R + (vnoise(p * (5.0 / R) + seed * 2.0) - 0.5) * 0.14 * R;
    float edge = smoothstep(-0.32 * R, 0.0, td + fl);
    float3 tcol = clayLit(fur * 0.86, clamp((p - b2) / (2.2 * R), -0.9, 0.9));
    tcol = lerp(tcol, fur * 1.12 + 0.04, edge * 0.55);
    over(acc, tcol, cover(td + fl, aa * 1.25) * lerp(1.0, 0.72, edge));

    if (hat < 0.5) {
        float2 eb = hc + float2(s * 0.22 * Hr, 0.68 * Hr);
        float4 e = squirrelEar(p, eb, eb + float2(s * 0.02 * Hr, 0.6 * Hr), 0.26 * Hr, fur * 0.7, fur * 0.45, aa);
        acc = e + acc * (1.0 - e.a);
    }
    float2 sh = tc + lerp(float2(s * 0.55 * R, -0.05 * R), float2(s * 0.3 * R, 0.45 * R), up);
    float2 paw;
    float ph = nib * 6.2832;
    if (prop > 1.5) paw = float2(tc.x + s * 1.0 * R + sin(ph) * 0.25 * R, 0.12 * R + 0.25 * R * max(sin(ph), 0.0));
    else if (prop > 0.5) paw = hc + float2(s * 0.5 * Hr, -0.85 * Hr + sin(ph) * 0.06 * Hr);
    else paw = lerp(float2(tc.x + s * (0.72 + 0.45 * stretch) * R, 0.1 * R), tc + float2(s * 0.5 * R, 0.2 * R), up);
    float2 pawB = prop > 1.5 ? float2(tc.x + s * 1.0 * R - sin(ph) * 0.25 * R, 0.12 * R + 0.25 * R * max(-sin(ph), 0.0)) : paw + float2(-s * 0.18 * R, -0.08 * R);
    over(acc, fur * 0.72, cover(sdSeg(p, sh + float2(-s * 0.1 * R, 0.0), pawB, hb) - 0.15 * R, aa));
    float2 fc = float2(hip.x + s * 0.5 * R, 0.15 * R);
    over(acc, clayLit(fur * 0.88, clamp((p - fc) / float2(0.6 * R, 0.2 * R), -0.9, 0.9)), cover((length((p - fc) / float2(0.58 * R, 0.17 * R)) - 1.0) * 0.17 * R, aa));
    float2 hq = (p - hip) / float2(0.64 * R, 0.6 * R);
    float2 tq = (p - tc) / tr;
    float body = sminK((length(hq) - 1.0) * 0.6 * R, (length(tq) - 1.0) * min(tr.x, tr.y), 0.3 * R);
    body = sminK(body, sdSeg(p, tc, hc, hb) - 0.4 * R, 0.2 * R);
    if (body < aa * 2.0) {
        float3 bc = clayLit(fur, clamp((p - tc) / (tr * 1.25), -0.95, 0.95));
        float under = smoothstep(-0.05, -0.6, tq.y);
        float front = smoothstep(0.1, 0.55, tq.x * s) * smoothstep(0.95, -0.1, tq.y);
        bc = lerp(bc, clayLit(cream, clamp(tq * 0.8, -0.9, 0.9)), lerp(under, front, up) * 0.95);
        bc *= 1.0 + 0.06 * (1.0 - smoothstep(0.4, 1.0, length(hq)));
        over(acc, bc, cover(body, aa));
    }
    float2 hq2 = (p - hc) / Hr;
    float head = (length(hq2 / float2(1.0, 0.92)) - 1.0) * Hr;
    float2 sc = hc + float2(s * 0.52 * Hr, -0.2 * Hr);
    head = sminK(head, (length((p - sc) / float2(0.6 * Hr, 0.44 * Hr)) - 1.0) * 0.44 * Hr, 0.25 * Hr);
    float2 ck = hc + float2(s * 0.22 * Hr, -0.42 * Hr);
    head = sminK(head, length(p - ck) - (0.3 + 0.26 * cheek) * Hr, 0.2 * Hr);
    if (head < aa * 2.0) {
        float3 hcol = clayLit(fur, clamp(hq2 * 0.85, -0.95, 0.95));
        float muz = smoothstep(0.05, -0.55, hq2.y) * smoothstep(-0.3, 0.5, hq2.x * s);
        hcol = lerp(hcol, clayLit(cream, clamp(hq2, -0.9, 0.9)), muz * 0.9);
        over(acc, hcol, cover(head, aa));
    }
    float2 nc = hc + float2(s * 1.08 * Hr, -0.14 * Hr);
    over(acc, float3(0.24, 0.14, 0.11), cover(length((p - nc) / float2(1.0, 0.8)) - 0.13 * Hr, aa));
    float2 mc = hc + float2(s * 0.9 * Hr, -0.42 * Hr);
    float open = (prop > 0.5 && prop < 1.5) ? max(sin(ph * 2.0), 0.0) : 0.0;
    over(acc, float3(0.3, 0.16, 0.12), cover(length((p - mc) / float2(1.6, 1.0 + open)) - 0.08 * Hr, aa) * 0.8);
    float2 ec = hc + float2(s * 0.4 * Hr, 0.16 * Hr);
    over(acc, cream, cover(length((p - ec) / float2(0.9, 1.0)) - 0.31 * Hr, aa));
    float er = 0.23 * Hr;
    float2 eq = (p - ec) / float2(0.9, 1.0);
    float close = max(max(blink, squint), 1.0 - smoothstep(0.2, 0.7, wake));
    if (close < 0.55) {
        over(acc, float3(0.07, 0.05, 0.05), cover(length(eq - look * er * 0.12) - er, aa));
        over(acc, float3(1.0, 1.0, 1.0), cover(length(eq - look * er * 0.12 - float2(-0.32, 0.36) * er) - er * 0.32, aa));
    } else {
        float arc = abs(length(eq - float2(0.0, -er * 0.6)) - er * 0.95) - 0.22;
        over(acc, float3(0.15, 0.08, 0.06), cover(max(arc, -(eq.y + er * 0.05)), aa));
    }
    if (hat < 0.5) {
        float2 eb = hc + float2(-s * 0.16 * Hr, 0.7 * Hr);
        float4 e = squirrelEar(p, eb, eb + float2(-s * 0.12 * Hr, 0.72 * Hr), 0.3 * Hr, fur * 0.95, fur * 0.5, aa);
        acc = e + acc * (1.0 - e.a);
    } else {
        float2 h0 = hc + float2(-s * 0.05 * Hr, 0.8 * Hr);
        float brim = (length((p - h0) / float2(1.0, 0.22)) - Hr) * 0.22;
        float2 mid = h0 + float2(-s * 0.08 * Hr, 0.85 * Hr);
        float2 apex = mid + float2(-s * 0.6 * Hr, 0.55 * Hr);
        float cone = min(sdSeg(p, h0, mid, hb) - lerp(0.55, 0.32, hb) * Hr, sdSeg(p, mid, apex, hb) - lerp(0.32, 0.05, hb) * Hr);
        over(acc, clayLit(float3(0.2, 0.12, 0.27), clamp((p - mid) / (Hr * 1.2), -0.9, 0.9)), cover(min(brim, cone), aa));
        float band = max(abs(p.y - h0.y - 0.22 * Hr) - 0.11 * Hr, sdSeg(p, h0, mid, hb) - 0.56 * Hr);
        over(acc, float3(0.98, 0.55, 0.12), cover(band, aa));
    }
    over(acc, clayLit(fur * 0.95, float2(s * 0.3, 0.2)), cover(sdSeg(p, sh, paw, hb) - 0.16 * R, aa));
    over(acc, clayLit(fur * 0.9, float2(s * 0.3, 0.3)), cover(length(p - paw) - 0.18 * R, aa));
    return acc;
}

// ---------------------------------------------------------------- Magpie (species 7)
float4 drawMagpie(Figure F, float2 p, float aa, float time) {
    float headDx = F.f[1].w;
    float headDy = F.f[2].x, flap = F.f[2].y, fly = saturate(F.f[2].z), blink = F.f[2].w;
    float peck = F.f[3].z, side = F.f[3].w;
    float tailWag = F.f[5].y, squint = F.f[5].z, wake = F.f[5].w;
    float bodyR = F.f[6].x, hr = F.f[6].y, beak = F.f[6].w;
    p.x *= side >= 0.0 ? 1.0 : -1.0;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    float3 ink = float3(0.07, 0.07, 0.09);
    float3 blue = float3(0.16, 0.34, 0.56), green = float3(0.16, 0.4, 0.34), violet = float3(0.32, 0.2, 0.46);
    float3 white = float3(0.97, 0.97, 0.96);
    float tilt = lerp(0.34, 0.04, fly) - peck * 0.45;
    float2 bc = float2(-0.4, lerp(4.4, 0.4, fly) + bodyR * 0.8);
    float2 q = rot2(p - bc, -tilt);
    float hb;
    if (fly < 0.5) {
        for (int i = 0; i < 2; i++) {
            float2 hip = bc + float2(0.6 - i * 1.5, -bodyR * 0.55);
            float2 foot = float2(hip.x + 0.4, 0.35);
            float leg = min(sdSeg(p, hip, foot, hb) - 0.42, sdSeg(p, foot - float2(1.2, 0.0), foot + float2(1.5, 0.0), hb) - 0.3);
            over(acc, ink * (i == 0 ? 1.6 : 1.2), cover(leg, aa));
        }
    }
    float2 sh = float2(bodyR * 0.2, bodyR * 0.32);
    float w = 1.15 * sin(flap) + 0.15;
    if (fly > 0.5) {
        float wf = w * 0.85 + 0.12;
        float2 d = float2(-cos(wf), sin(wf));
        float along = dot(q - sh, d), across = dot(q - sh, float2(-d.y, d.x));
        float L = bodyR * 2.2;
        float wing = (length(float2((along - L * 0.5) / (L * 0.5), across / (bodyR * 0.42 * (1.1 - along / L * 0.5)))) - 1.0) * bodyR * 0.36;
        float t = along / L;
        float3 wc = lerp(ink + blue * 0.2, white * 0.72, smoothstep(0.52, 0.64, t) * (1.0 - smoothstep(0.84, 0.93, t)) * smoothstep(-0.7, 0.1, across / bodyR));
        over(acc, wc, cover(wing, aa));
    }
    {
        float2 t0 = float2(-bodyR * 0.85, -bodyR * 0.05);
        float2 t1 = float2(-bodyR * 3.4, lerp(bodyR * 0.2, -bodyR * 0.05, fly) + tailWag * 3.5);
        float tail = sdSeg(q, t0, t1, hb) - bodyR * (0.19 + 0.16 * sin(min(hb * 1.25, 1.0) * 3.14159 * 0.85));
        float2 td = normalize(t1 - t0);
        float across = dot(q - t0, float2(-td.y, td.x)) / (bodyR * 0.3);
        float3 sheen = lerp(green, lerp(blue, violet, 0.4), hb);
        float3 tc = lerp(ink, sheen, 0.18 + 0.3 * saturate(across + 0.4));
        tc = lerp(tc, sheen * 1.6 + 0.05, smoothstep(0.35, 0.0, abs(across - 0.45)) * 0.35);
        over(acc, tc, cover(tail, aa));
    }
    float2 bq = q / float2(bodyR * 1.2, bodyR * 0.82);
    float body = (length(bq) - 1.0) * bodyR * 0.82;
    if (body < aa * 2.0) {
        float bel = smoothstep(0.2, -0.2, bq.y) * smoothstep(-0.9, -0.55, bq.x) * smoothstep(0.62, 0.3, bq.x);
        over(acc, clayLit(lerp(ink, white, bel), clamp(bq * float2(0.8, 1.0), -0.95, 0.95)), cover(body, aa));
    }
    if (fly < 0.5) {
        float2 wq = rot2(q - float2(-bodyR * 0.35, bodyR * 0.16), 0.16) / float2(bodyR * 1.0, bodyR * 0.48);
        float wing = (length(wq) - 1.0) * bodyR * 0.48;
        float3 wc = lerp(ink, blue * 0.85, 0.4 + 0.4 * saturate(-wq.x));
        float scap = smoothstep(0.05, 0.2, wq.y) * smoothstep(-0.3, -0.05, wq.x) * smoothstep(0.85, 0.6, wq.x);
        wc = lerp(wc, white, scap);
        wc *= 0.9 + 0.14 * saturate(wq.y + 0.4);
        over(acc, wc, cover(wing, aa));
    } else {
        float2 d = float2(-cos(w), sin(w));
        float along = dot(q - sh, d), across = dot(q - sh, float2(-d.y, d.x));
        float L = bodyR * 2.35;
        float wing = (length(float2((along - L * 0.5) / (L * 0.5), across / (bodyR * 0.44 * (1.1 - along / L * 0.5)))) - 1.0) * bodyR * 0.38;
        float t = along / L;
        float3 wc = lerp(ink + blue * 0.22, white, smoothstep(0.52, 0.64, t) * (1.0 - smoothstep(0.84, 0.93, t)) * smoothstep(-0.7, 0.1, across / bodyR));
        wc *= 0.85 + 0.25 * saturate(across / (bodyR * 0.4) + 0.5);
        over(acc, wc, cover(wing, aa));
    }
    float2 hc = bc + rot2(float2(bodyR * 1.05, bodyR * 0.62), tilt * 0.6) + float2(headDx, headDy) + float2(1.8, -2.6) * peck;
    float hd = sminK(length(p - hc) - hr, sdSeg(p, hc, bc + float2(bodyR * 0.6, bodyR * 0.2), hb) - hr * 0.7, hr * 0.4);
    if (hd < aa * 2.0) {
        float3 col = clayLit(ink, clamp((p - hc) / hr, -0.95, 0.95));
        col += blue * 0.12 * saturate(1.0 - length(p - hc - float2(-hr * 0.3, hr * 0.4)) / hr);
        over(acc, col, cover(hd, aa));
    }
    {
        float2 b0 = hc + float2(hr * 0.8, -hr * 0.08);
        float up = sdSeg(p, b0, b0 + float2(hr * 0.85, -hr * 0.12), hb) - lerp(hr * 0.24, 0.12, hb);
        float lo = sdSeg(p, b0 - float2(0.0, hr * 0.12), b0 + float2(hr * 0.7, -hr * 0.3 - beak * hr * 0.45), hb) - lerp(hr * 0.17, 0.1, hb);
        over(acc, float3(0.1, 0.1, 0.12), cover(min(up, lo), aa));
    }
    float2 ec = hc + float2(hr * 0.32, hr * 0.16);
    float close = max(max(blink, squint), 1.0 - smoothstep(0.2, 0.7, wake));
    if (close < 0.55) {
        over(acc, float3(0.2, 0.13, 0.1), cover(length(p - ec) - hr * 0.24, aa));
        over(acc, float3(0.02, 0.02, 0.02), cover(length(p - ec) - hr * 0.15, aa));
        over(acc, float3(1.0, 1.0, 1.0), cover(length(p - ec - float2(-hr * 0.08, hr * 0.09)) - hr * 0.08, aa));
    } else {
        over(acc, float3(0.25, 0.25, 0.25), cover(abs(p.y - ec.y) - 0.25, aa) * step(abs(p.x - ec.x), hr * 0.24));
    }
    return acc;
}

float4 drawResident(Figure F, int species, float2 p, float aa, float time) {
    float4 c = float4(0.0, 0.0, 0.0, 0.0);
    if (species == 1) c = drawKid(F, p, aa, time);
    else if (species == 2) c = drawLion(F, p, aa, time);
    else if (species == 3) c = drawRabbit(F, p, aa, time);
    else if (species == 4) c = drawMejiro(F, p, aa, time);
    else if (species == 5) c = drawFrog(F, p, aa, time);
    else if (species == 6) c = drawSquirrel(F, p, aa, time);
    else if (species == 7) c = drawMagpie(F, p, aa, time);
    float3 L = F.f[7].rgb;
    c.rgb = c.rgb * (1.0 + L * 0.9) + L * 0.06 * c.a;
    return c;
}

// ---------------------------------------------------------------- Snowman (species 0)
static const float3 woolColors[6] = {
    float3(0.78, 0.13, 0.14), float3(0.93, 0.66, 0.16), float3(0.13, 0.44, 0.30),
    float3(0.16, 0.27, 0.56), float3(0.93, 0.91, 0.84), float3(0.55, 0.20, 0.36)
};

void drawHat(inout float4 acc, float2 q, int type, float headR, float3 wool, float aa) {
    if (type == 1) {
        float brim = sdBox(q - float2(0.0, 0.7), float2(headR * 1.12, 0.8), 0.75);
        float2 cq = q - float2(0.0, 1.2 + headR * 0.7);
        float crown = sdBox(cq, float2(headR * 0.68 + cq.y * 0.04, headR * 0.72), 0.9);
        float3 felt = float3(0.085, 0.085, 0.10);
        float sheen = exp(-pow((q.x + headR * 0.32) / (headR * 0.22), 2.0)) * 0.09;
        over(acc, felt + sheen, cover(brim, aa));
        over(acc, felt + sheen + 0.02 * saturate(cq.y / headR), cover(crown, aa));
        float band = max(crown, abs(q.y - 2.4) - 1.0);
        over(acc, wool * 0.95, cover(band, aa));
        float cap = max(crown, -(cq.y - headR * 0.72 + 1.3));
        over(acc, float3(0.97, 0.98, 1.0), cover(cap, aa) * 0.95);
    } else if (type == 2) {
        float2 dq = (q - float2(0.0, 1.2)) / float2(headR * 1.0, headR * 0.98);
        float dome = max(length(dq) - 1.0, -q.y + 1.2) * headR * 0.98;
        float3 w = knit(wool, q, 2.6);
        float3 n = float3(dq.x, dq.y, sqrt(max(1.0 - dot(dq, dq), 0.0)));
        w *= 0.78 + 0.32 * saturate(dot(n, normalize(float3(-0.5, 0.6, 0.6))));
        over(acc, w, cover(dome, aa));
        float cuff = sdBox(q - float2(0.0, 1.5), float2(headR * 1.07, 1.75), 1.4);
        float3 cream = knit(float3(0.95, 0.93, 0.88), q, 3.2);
        over(acc, lerp(cream, w, 0.12), cover(cuff, aa));
        float2 pp = q - float2(0.0, 1.2 + headR * 0.98 + 1.4);
        float pr = 2.5 + (vnoise(float2(atan2(pp.y, pp.x) * 3.0, 1.0)) - 0.5) * 0.8;
        float3 pn = normalize(float3(pp / pr, 0.6));
        over(acc, float3(0.96, 0.95, 0.92) * (0.82 + 0.25 * saturate(dot(pn, normalize(float3(-0.5, 0.6, 0.6))))), cover(length(pp) - pr, aa));
    } else if (type == 3) {
        float hgt = headR;
        float2 pq = q - float2(0.0, 0.6 + hgt * 0.5);
        float wTop = headR * 0.72, wBot = headR * 0.92;
        float halfW = lerp(wBot, wTop, saturate(pq.y / hgt + 0.5));
        float pail = max(abs(pq.x) - halfW, abs(pq.y) - hgt * 0.5);
        float rim = sdBox(q - float2(0.0, 0.7), float2(headR, 0.75), 0.6);
        float3 metal = float3(0.46, 0.53, 0.62);
        float band = 0.5 + 0.5 * sin(pq.x / max(halfW, 0.1) * 3.2 + 1.2);
        metal *= 0.72 + 0.45 * band;
        over(acc, metal, cover(pail, aa));
        over(acc, metal * 1.12, cover(rim, aa));
        float cap = max(pail, -(pq.y - hgt * 0.5 + 1.1));
        over(acc, float3(0.97, 0.98, 1.0), cover(cap, aa) * 0.95);
    } else if (type == 4) {
        float2 hq = q - float2(0.0, -headR * 0.78);
        float arc = max(abs(length(hq) - headR * 1.07) - 1.05, -hq.y + headR * 0.05);
        float3 bandCol = knit(wool * 0.92, q, 4.0) * (0.8 + 0.3 * saturate(hq.y / headR - hq.x / headR * 0.5));
        over(acc, bandCol, cover(arc, aa));
        for (int s = -1; s <= 1; s += 2) {
            float2 mq = hq - float2(s * headR * 0.98, 0.0);
            float mr = headR * 0.36 + (vnoise(float2(atan2(mq.y, mq.x) * 3.0, float(s))) - 0.5) * 0.6;
            float3 mn = normalize(float3(mq / mr, 0.7));
            over(acc, knit(wool, q, 5.0) * (0.75 + 0.35 * saturate(dot(mn, normalize(float3(-0.5, 0.6, 0.6))))), cover(length(mq) - mr, aa));
        }
    }
}

void drawArm(inout float4 acc, float2 p, float side, float ang, float bodyR, float sx, float sy, float aa, float a) {
    float2 sh = float2(side * bodyR * sx * 0.62, bodyR * sy * 1.38);
    float2 dir = float2(side * cos(ang), sin(ang));
    float L = bodyR * 1.35;
    float hb;
    float d = sdSeg(p, sh, sh + dir * L, hb) - lerp(0.95, 0.5, hb);
    float2 f1 = sh + dir * L * 0.62;
    d = min(d, sdSeg(p, f1, f1 + rot2(dir, side * 0.7) * L * 0.34, hb) - lerp(0.6, 0.35, hb));
    float2 f2 = sh + dir * L * 0.84;
    d = min(d, sdSeg(p, f2, f2 + rot2(dir, -side * 0.55) * L * 0.2, hb) - 0.4);
    over(acc, float3(0.31, 0.215, 0.15), cover(d, aa) * a);
}

struct FigOut {
    float4 pos : SV_Position;
    float2 local : TEXCOORD0;
    nointerpolation uint iid : TEXCOORD1;
};

FigOut figV(uint vid : SV_VertexID, uint iid : SV_InstanceID) {
    Figure F = g_figs[iid];
    float sc = max(F.f[0].z, 0.01);
    float bodyR = F.f[6].x, headR = F.f[6].y;
    bool hatOnly = F.f[4].w > 0.5;
    int species = int(F.f[4].y + 0.5);
    float2 lo, hi;
    if (hatOnly) { lo = float2(-headR * 2.0, -headR * 1.2); hi = float2(headR * 2.0, headR * 2.6); }
    else if (species == 2) { lo = float2(-40.0, -4.0); hi = float2(40.0, bodyR * 2.0 + headR * 2.2 + 30.0); }
    else if (species == 6) { lo = float2(-bodyR * 3.8, -2.0); hi = float2(bodyR * 3.8, bodyR * 4.8); }
    else if (species == 7) { lo = float2(-bodyR * 5.0, -bodyR * 2.6); hi = float2(bodyR * 5.0, bodyR * 4.6); }
    else if (species == 5) {
        lo = float2(-bodyR * 1.9, -bodyR * 1.3);
        hi = float2(bodyR * 1.9, bodyR * 2.2);
        lo = min(lo, F.f[6].zw - 3.0);
        hi = max(hi, F.f[6].zw + 3.0);
    } else {
        lo = float2(-bodyR - 20.0, -6.0);
        hi = float2(bodyR + 20.0, bodyR * 2.0 + headR * 3.4 + 12.0);
    }
    float2 t = quadV[vid] * 0.5 + 0.5;
    float2 l = lerp(lo, hi, t);
    float2 r = rot2(l, F.f[1].z);
    float2 wp = float2(F.f[0].x + r.x * sc, F.f[0].y - r.y * sc);
    FigOut o;
    o.pos = float4(toNDC(wp), 0.0, 1.0);
    o.local = l;
    o.iid = iid;
    return o;
}

float4 figF(FigOut inp) : SV_Target {
    Figure F = g_figs[inp.iid];
    float2 p = inp.local;
    float aa = max(abs(ddx(p.x)), abs(ddy(p.y))) * 0.9 + 1e-4;
    float alpha = F.f[0].w;
    float facing = F.f[1].x, sy = F.f[1].y, headDx = F.f[1].w;
    float headDy = F.f[2].x, armR = F.f[2].y, armL = F.f[2].z, blink = F.f[2].w;
    float2 look = F.f[3].xy;
    float held = F.f[3].z, side = F.f[3].w;
    int hatType = int(F.f[4].x + 0.5);
    int scarf = int(F.f[4].z + 0.5);
    bool hatOnly = F.f[4].w > 0.5;
    float seed = F.f[5].x, tail = F.f[5].y, squint = F.f[5].z, wake = F.f[5].w;
    float bodyR = F.f[6].x, headR = F.f[6].y;
    bool armsFront = F.f[6].z > 0.5;
    float mouth = F.f[6].w;
    float3 wool = woolColors[clamp(scarf, 0, 5)];
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);

    if (hatOnly) {
        drawHat(acc, p, hatType, headR, woolColors[(hatType * 2) % 6], aa);
        return acc * alpha;
    }
    int species = int(F.f[4].y + 0.5);
    if (species > 0) return drawResident(F, species, p, aa, u_time) * alpha;

    float sx = 1.0 / sqrt(max(sy, 0.4));
    float2 cb = float2(0.0, bodyR * sy);
    float2 ch = float2(headDx, 2.0 * bodyR * sy + headR * 0.72 + headDy);
    float wa = smoothstep(0.35, 1.0, wake);

    if (!armsFront) {
        drawArm(acc, p, 1.0, armR, bodyR, sx, sy, aa, wa);
        drawArm(acc, p, -1.0, armL, bodyR, sx, sy, aa, wa);
    }

    float2 db = (p - cb) / float2(bodyR * sx, bodyR * sy);
    float lb = length(db);
    float bodyD = (lb - 1.0) * bodyR * min(sx, sy);
    float cvb = cover(bodyD, aa);
    if (cvb > 0.0) {
        float3 col = snowLit(min(lb, 0.999) * normalize(db + 1e-5), p, seed, u_time);
        float aoHead = 1.0 - 0.2 * saturate(1.0 - (length(p - ch) - headR) / (headR * 0.55));
        float aoGround = 1.0 - 0.16 * saturate(1.0 - p.y / 3.5);
        over(acc, col * aoHead * aoGround, cvb);
    }
    if (wa > 0.0 && abs(facing) < 0.97) {
        for (int i = 0; i < 2; i++) {
            float2 bc = float2(facing * bodyR * sx * 0.45, cb.y + bodyR * sy * (0.5 - 0.42 * i));
            float br = 1.05;
            over(acc, coalLit((p - bc) / br), cover(length(p - bc) - br, aa) * wa * (1.0 - smoothstep(0.75, 0.97, abs(facing))));
        }
    }
    float neckY = 2.0 * bodyR * sy + 0.3;
    if (scarf >= 0 && wa > 0.0) {
        float ts = side >= 0.0 ? -1.0 : 1.0;
        float2 t0 = float2(ts * headR * 0.55 + headDx * 0.5, neckY - 0.6);
        float2 tdir = float2(sin(tail), -cos(tail));
        float hb;
        float td = sdSeg(p, t0, t0 + tdir * bodyR * 0.95, hb) - 1.55;
        float3 tc = knit(wool, float2(dot(p - t0, float2(-tdir.y, tdir.x)), hb * 8.0) * 2.0, 2.0);
        tc *= (fmod(floor(hb * 3.999), 2.0) < 0.5) ? 1.0 : 0.88;
        over(acc, tc * 0.95, cover(td, aa) * wa);
        float2 fe = t0 + tdir * bodyR * 0.95;
        for (int i2 = -1; i2 <= 1; i2++) {
            float2 fss = fe + float2(-tdir.y, tdir.x) * (i2 * 0.95);
            over(acc, wool * 0.85, cover(sdSeg(p, fss, fss + tdir * 2.0, hb) - 0.35, aa) * wa);
        }
    }
    float2 dh = (p - ch) / headR;
    float lh = length(dh);
    float cvh = cover((lh - 1.0) * headR, aa);
    if (cvh > 0.0) {
        over(acc, snowLit(min(lh, 0.999) * normalize(dh + 1e-5), p + 37.0, seed + 1.0, u_time), cvh);
    }
    if (scarf >= 0 && wa > 0.0) {
        float2 q = p - float2(headDx * 0.6, neckY);
        q.y += 0.08 * q.x * q.x / headR;
        float sd = sdBox(q, float2(headR * 0.98, 1.85), 1.6);
        float3 sc = knit(wool, p, 2.4);
        float cyl = q.x / (headR * 0.98);
        sc *= 0.78 + 0.3 * saturate(1.0 - pow(cyl + 0.35, 2.0));
        over(acc, sc, cover(sd, aa) * wa);
    }
    if (wake > 0.05) {
        float fx = facing;
        float ox = fx * headR * 0.42;
        float sep = headR * 0.33 * (1.0 - 0.32 * abs(fx));
        float ey = ch.y + headR * 0.16;
        float surprise = saturate(-mouth - 0.8) * 5.0;
        float er = 1.1 * (1.0 + 0.25 * surprise) * smoothstep(0.0, 0.6, wake);
        float close = max(max(blink, squint), 1.0 - smoothstep(0.2, 0.7, wake));
        for (int i3 = -1; i3 <= 1; i3 += 2) {
            float2 ec = float2(ch.x + ox + i3 * sep, ey) + look * 0.45;
            bool far = (fx > 0.0 && i3 < 0) || (fx < 0.0 && i3 > 0);
            float fa = far ? 1.0 - smoothstep(0.6, 0.92, abs(fx)) : 1.0;
            float2 ed = (p - ec) / float2(er, max(er * (1.0 - close), 0.28));
            float dd = (length(ed) - 1.0) * er * max(1.0 - close, 0.28);
            over(acc, coalLit(ed * 0.9), cover(dd, aa) * fa);
        }
        float2 mc = float2(ch.x + ox * 1.05, ch.y - headR * 0.42);
        if (surprise > 0.5) {
            float2 md = (p - mc) / float2(1.05, 1.3);
            over(acc, float3(0.09, 0.08, 0.1), cover((length(md) - 1.0) * 1.05, aa) * smoothstep(0.5, 1.0, wake));
        } else {
            for (int k = -2; k <= 2; k++) {
                float2 dc = mc + float2(k * 1.3 * (1.0 - 0.3 * abs(fx)), mouth * 0.28 * k * k);
                over(acc, float3(0.09, 0.085, 0.1), cover(length(p - dc) - 0.52, aa) * smoothstep(0.5, 1.0, wake));
            }
        }
        float sgn = fx >= 0.0 ? 1.0 : -1.0;
        float2 root = float2(ch.x + fx * headR * 0.62, ch.y - headR * 0.05);
        float2 ndir = normalize(float2(sgn * max(abs(fx), 0.02), -0.12));
        float nl = 1.0 + 6.2 * abs(fx);
        float hb;
        float nd = sdSeg(p, root, root + ndir * nl, hb) - lerp(1.4, 0.22, hb);
        float3 carrot = float3(0.97, 0.47, 0.13);
        float lit = 0.8 + 0.3 * saturate((p.y - root.y) / 1.4 + 0.5);
        float ridge = 1.0 - 0.18 * smoothstep(0.25, 0.0, abs(frac(hb * 3.0) - 0.5) - 0.32);
        over(acc, carrot * lit * ridge, cover(nd, aa) * smoothstep(0.3, 0.8, wake));
    }
    if (hatType > 0 && wa > 0.0) {
        float2 anchor = ch + float2(facing * headR * 0.08, headR * 0.8);
        float2 q = rot2(p - anchor, -headDx * 0.03);
        float4 hacc = float4(0.0, 0.0, 0.0, 0.0);
        drawHat(hacc, q, hatType, headR, hatType == 2 ? wool : woolColors[(clamp(scarf, 0, 5) + 3) % 6], aa);
        over(acc, hacc.a > 0.0 ? hacc.rgb / hacc.a : float3(0.0, 0.0, 0.0), hacc.a * wa);
    }
    if (armsFront) {
        drawArm(acc, p, 1.0, armR, bodyR, sx, sy, aa, wa);
        drawArm(acc, p, -1.0, armL, bodyR, sx, sy, aa, wa);
    }
    if (held > 0.1) {
        float ang = side > 0.0 ? armR : armL;
        float2 sh = float2(side * bodyR * sx * 0.62, bodyR * sy * 1.38);
        float2 hc = sh + float2(side * cos(ang), sin(ang)) * bodyR * 1.35 * 0.95;
        float2 dd = (p - hc) / held;
        float cv = cover((length(dd) - 1.0) * held, aa);
        if (cv > 0.0) over(acc, snowLit(min(length(dd), 0.999) * normalize(dd + 1e-5), p * 2.0, seed + 5.0, u_time), cv);
    }
    float3 L = F.f[7].rgb;
    acc.rgb = acc.rgb * (1.0 + L * 0.8) + L * 0.05 * acc.a;
    return acc * alpha;
}
