use crate::gpu_types::{
    FigureGPU, FireworkUniforms, FlakeGPU, LabelDraw, LabelGPU, LabelSpec, PileGPU, SpriteGPU,
    StarGPU, Uniforms,
};
use crate::rng::{V2, V4};
use std::collections::HashMap;
use std::ffi::c_void;
use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
    D3D11_SRV_DIMENSION_BUFFER,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext,
    ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState,
    ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER,
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BLEND_DESC,
    D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC,
    D3D11_BUFFER_SRV, D3D11_BUFFER_SRV_0, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_CPU_ACCESS_WRITE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CULL_NONE, D3D11_FILL_SOLID,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_MAP_WRITE_DISCARD, D3D11_RASTERIZER_DESC,
    D3D11_RESOURCE_MISC_BUFFER_STRUCTURED, D3D11_SAMPLER_DESC, D3D11_SDK_VERSION,
    D3D11_SHADER_RESOURCE_VIEW_DESC, D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_SUBRESOURCE_DATA,
    D3D11_TEXTURE2D_DESC, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC,
    D3D11_VIEWPORT,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, SetBkMode,
    SetTextColor, TextOutW, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CreateFontW, DIB_RGB_COLORS,
    FW_BOLD, FW_NORMAL, GetTextExtentPoint32W, TRANSPARENT,
};

const FLAKE_VS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/flake_vs.cso"));
const FLAKE_PS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/flake_ps.cso"));
const PILE_VS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pile_vs.cso"));
const PILE_PS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pile_ps.cso"));
const SPRITE_VS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sprite_vs.cso"));
const SPRITE_PS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sprite_ps.cso"));
const FIG_VS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fig_vs.cso"));
const FIG_PS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fig_ps.cso"));
const STAR_VS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/star_vs.cso"));
const STAR_PS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/star_ps.cso"));
const LABEL_VS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/label_vs.cso"));
const LABEL_PS_CSO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/label_ps.cso"));

const MOON_JPG: &[u8] = include_bytes!("../assets/moon.jpg");
const MILKYWAY_JPG: &[u8] = include_bytes!("../assets/milkyway.jpg");

struct DynStructuredBuffer {
    buf: Option<ID3D11Buffer>,
    srv: Option<ID3D11ShaderResourceView>,
    cap_bytes: usize,
    stride: usize,
}

impl DynStructuredBuffer {
    fn new(stride: usize) -> Self {
        Self {
            buf: None,
            srv: None,
            cap_bytes: 0,
            stride,
        }
    }

    fn calc_cap(stride: usize, len: usize) -> (usize, usize) {
        let min_elems = (4096 + stride - 1) / stride;
        let elems = (len * 3 / 2).max(min_elems).max(16);
        (elems, elems * stride)
    }

    fn upload<T>(&mut self, device: &ID3D11Device, ctx: &ID3D11DeviceContext, data: &[T]) -> Option<&ID3D11ShaderResourceView> {
        if data.is_empty() {
            return None;
        }
        let needed = data.len() * self.stride;
        if needed > self.cap_bytes || self.buf.is_none() {
            let (count, cap) = Self::calc_cap(self.stride, data.len());
            let desc = D3D11_BUFFER_DESC {
                ByteWidth: cap as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32,
                StructureByteStride: self.stride as u32,
            };
            let mut buf = None;
            unsafe {
                device.CreateBuffer(&desc, None, Some(&mut buf)).ok()?;
            }
            let buf = buf?;
            let srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_UNKNOWN,
                ViewDimension: D3D11_SRV_DIMENSION_BUFFER,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Buffer: D3D11_BUFFER_SRV {
                        Anonymous1: D3D11_BUFFER_SRV_0 { FirstElement: 0 },
                        Anonymous2: windows::Win32::Graphics::Direct3D11::D3D11_BUFFER_SRV_1 {
                            NumElements: count as u32,
                        },
                    },
                },
            };
            let mut srv = None;
            unsafe {
                device.CreateShaderResourceView(&buf, Some(&srv_desc), Some(&mut srv)).ok()?;
            }
            self.buf = Some(buf);
            self.srv = srv;
            self.cap_bytes = cap;
        }
        let buf = self.buf.as_ref()?;
        unsafe {
            let mut mapped = std::mem::zeroed();
            if ctx.Map(buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
                std::ptr::copy_nonoverlapping(
                    data.as_ptr() as *const u8,
                    mapped.pData as *mut u8,
                    needed,
                );
                ctx.Unmap(buf, 0);
            }
        }
        self.srv.as_ref()
    }
}

struct Pipeline {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
}

struct LabelAtlas {
    tex: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
    entries: HashMap<LabelSpec, (V4, f32)>,
    x: i32,
    y: i32,
    row_h: i32,
    w: i32,
    h: i32,
}

impl LabelAtlas {
    fn new(device: &ID3D11Device) -> windows::core::Result<Self> {
        let w = 2048;
        let h = 1024;
        let zero = vec![0u8; (w * h * 4) as usize];
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let init = D3D11_SUBRESOURCE_DATA {
            pSysMem: zero.as_ptr() as *const c_void,
            SysMemPitch: (w * 4) as u32,
            SysMemSlicePitch: 0,
        };
        let mut tex = None;
        unsafe { device.CreateTexture2D(&desc, Some(&init), Some(&mut tex))?; }
        let tex = tex.unwrap();
        let mut srv = None;
        unsafe { device.CreateShaderResourceView(&tex, None, Some(&mut srv))?; }
        Ok(Self {
            tex,
            srv: srv.unwrap(),
            entries: HashMap::new(),
            x: 2,
            y: 2,
            row_h: 0,
            w,
            h,
        })
    }

    fn get_or_rasterize(&mut self, ctx: &ID3D11DeviceContext, spec: &LabelSpec) -> Option<(V4, f32)> {
        if let Some(e) = self.entries.get(spec) {
            return Some(*e);
        }
        let font_name: Vec<u16> = "Microsoft YaHei UI\0".encode_utf16().collect();
        let sz = spec.size_px.max(12);
        let weight = if spec.bold { FW_BOLD.0 as i32 } else { FW_NORMAL.0 as i32 };
        let glyphs: Vec<String> = if spec.vertical {
            spec.text.chars().map(|c| c.to_string()).collect()
        } else {
            vec![spec.text.clone()]
        };
        if glyphs.is_empty() {
            return None;
        }
        unsafe {
            let hdc = CreateCompatibleDC(None);
            let hfont = CreateFontW(
                -sz,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                windows::Win32::Graphics::Gdi::DEFAULT_CHARSET,
                windows::Win32::Graphics::Gdi::FONT_OUTPUT_PRECISION(0),
                windows::Win32::Graphics::Gdi::FONT_CLIP_PRECISION(0),
                windows::Win32::Graphics::Gdi::FONT_QUALITY(4),
                0,
                windows::core::PCWSTR(font_name.as_ptr()),
            );
            let old_font = SelectObject(hdc, hfont.into());
            let mut max_w = 0i32;
            let mut line_h = sz;
            let mut sizes = Vec::with_capacity(glyphs.len());
            for g in &glyphs {
                let u16s: Vec<u16> = g.encode_utf16().collect();
                let mut s = windows::Win32::Foundation::SIZE::default();
                let _ = GetTextExtentPoint32W(hdc, &u16s, &mut s);
                max_w = max_w.max(s.cx);
                line_h = line_h.max(s.cy);
                sizes.push((u16s, s));
            }
            let step = if spec.vertical { (sz as f32 * 1.08) as i32 } else { line_h };
            let pw = (max_w + 8).min(self.w - 8).max(4);
            let ph = (step * glyphs.len() as i32 + 8).min(self.h - 8).max(4);
            if self.x + pw > self.w - 2 {
                self.x = 2;
                self.y += self.row_h + 2;
                self.row_h = 0;
            }
            if self.y + ph > self.h - 2 {
                SelectObject(hdc, old_font);
                let _ = DeleteObject(hfont.into());
                let _ = DeleteDC(hdc);
                return None;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pw,
                    biHeight: -ph,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok();
            if let Some(hbmp) = bmp {
                let old_bmp = SelectObject(hdc, hbmp.into());
                std::ptr::write_bytes(bits as *mut u8, 0, (pw * ph * 4) as usize);
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, windows::Win32::Foundation::COLORREF(0x00FF_FFFF));
                for (i, (u16s, s)) in sizes.iter().enumerate() {
                    let lx = (pw - s.cx) / 2;
                    let ly = 4 + i as i32 * step;
                    let _ = TextOutW(hdc, lx, ly, u16s);
                }
                let raw = std::slice::from_raw_parts_mut(bits as *mut u8, (pw * ph * 4) as usize);
                // Convert white-on-black RGB luminance to RGBA alpha
                for px in raw.chunks_exact_mut(4) {
                    let a = px[0].max(px[1]).max(px[2]);
                    px[0] = 255;
                    px[1] = 255;
                    px[2] = 255;
                    px[3] = a;
                }
                let dst_box = windows::Win32::Graphics::Direct3D11::D3D11_BOX {
                    left: self.x as u32,
                    top: self.y as u32,
                    front: 0,
                    right: (self.x + pw) as u32,
                    bottom: (self.y + ph) as u32,
                    back: 1,
                };
                ctx.UpdateSubresource(&self.tex, 0, Some(&dst_box), raw.as_ptr() as *const c_void, (pw * 4) as u32, 0);
                SelectObject(hdc, old_bmp);
                let _ = DeleteObject(hbmp.into());
            }
            SelectObject(hdc, old_font);
            let _ = DeleteObject(hfont.into());
            let _ = DeleteDC(hdc);

            let uv = V4::new(
                self.x as f32 / self.w as f32,
                self.y as f32 / self.h as f32,
                (self.x + pw) as f32 / self.w as f32,
                (self.y + ph) as f32 / self.h as f32,
            );
            let e = (uv, pw as f32 / ph as f32);
            self.entries.insert(spec.clone(), e);
            self.x += pw + 2;
            self.row_h = self.row_h.max(ph);
            Some(e)
        }
    }

    fn build_instances(&mut self, ctx: &ID3D11DeviceContext, draws: &[LabelDraw]) -> Vec<LabelGPU> {
        let mut out = Vec::with_capacity(draws.len());
        for d in draws {
            if let Some((uv, aspect)) = self.get_or_rasterize(ctx, &d.spec) {
                let h = d.height * d.reveal.clamp(0.0, 1.0);
                let w = d.height * aspect;
                let uv_r = V4::new(uv.x, uv.y, uv.z, uv.y + (uv.w - uv.y) * d.reveal.clamp(0.0, 1.0));
                let c = d.center + V2::new(-d.rot.sin(), d.rot.cos()) * (h - d.height) * 0.5;
                out.push(LabelGPU {
                    a: V4::new(c.x, c.y, w, h),
                    b: uv_r,
                    c: d.tint,
                    d: V4::new(d.rot, if d.sky { 1.0 } else { 0.0 }, 0.0, 0.0),
                });
            }
        }
        out
    }
}

pub struct FrameData<'a> {
    pub origin: [f32; 2],
    pub size: [f32; 2],
    pub time: f32,
    pub scale: f32,
    pub fw_clock: f32,
    pub fw_wind: f32,
    pub occ: &'a [V4],
    pub win_occ: &'a [V4],
    pub flakes: &'a [FlakeGPU],
    pub far_range: std::ops::Range<usize>,
    pub mid_range: std::ops::Range<usize>,
    pub near_range: std::ops::Range<usize>,
    pub sky: &'a [SpriteGPU],
    pub stars: &'a [StarGPU],
    pub piles: &'a [PileGPU],
    pub heights: &'a [f32],
    pub back: &'a [SpriteGPU],
    pub figures: &'a [FigureGPU],
    pub front: &'a [SpriteGPU],
    pub labels: &'a [LabelDraw],
    pub glass: &'a [SpriteGPU],
}

pub struct Renderer {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    _dcomp_dev: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    swapchain: IDXGISwapChain1,
    rtv: Option<ID3D11RenderTargetView>,
    width: u32,
    height: u32,

    blend_pma: ID3D11BlendState,
    rasterizer: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
    cb_uniforms: ID3D11Buffer,
    cb_fw: ID3D11Buffer,

    flake_pso: Pipeline,
    pile_pso: Pipeline,
    sprite_pso: Pipeline,
    fig_pso: Pipeline,
    star_pso: Pipeline,
    label_pso: Pipeline,

    moon_srv: ID3D11ShaderResourceView,
    sky_srv: ID3D11ShaderResourceView,
    atlas: LabelAtlas,

    b_occ: DynStructuredBuffer,
    b_occ_win: DynStructuredBuffer,
    b_flakes_far: DynStructuredBuffer,
    b_flakes_mid: DynStructuredBuffer,
    b_flakes_near: DynStructuredBuffer,
    b_piles: DynStructuredBuffer,
    b_heights: DynStructuredBuffer,
    b_sky: DynStructuredBuffer,
    b_stars: DynStructuredBuffer,
    b_back: DynStructuredBuffer,
    b_figs: DynStructuredBuffer,
    b_front: DynStructuredBuffer,
    b_glass: DynStructuredBuffer,
    b_labels: DynStructuredBuffer,
}

impl Renderer {
    pub fn new(hwnd: HWND, width: u32, height: u32) -> windows::core::Result<Self> {
        let w = width.max(16);
        let h = height.max(16);

        let mut device = None;
        let mut ctx = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                windows::Win32::Foundation::HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )?;
        }
        let device = device.unwrap();
        let ctx = ctx.unwrap();

        let dxgi_dev: IDXGIDevice = device.cast()?;
        let adapter = unsafe { dxgi_dev.GetAdapter()? };
        let factory: IDXGIFactory2 = unsafe { adapter.GetParent()? };

        let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 3,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let swapchain = unsafe { factory.CreateSwapChainForComposition(&dxgi_dev, &sc_desc, None)? };

        let dcomp_dev: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_dev)? };
        let dcomp_target = unsafe { dcomp_dev.CreateTargetForHwnd(hwnd, true)? };
        let dcomp_visual = unsafe { dcomp_dev.CreateVisual()? };
        unsafe {
            dcomp_visual.SetContent(&swapchain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_dev.Commit()?;
        }

        let rtv = create_rtv(&device, &swapchain)?;

        // Premultiplied alpha blend state
        let mut bd = D3D11_BLEND_DESC::default();
        bd.RenderTarget[0].BlendEnable = true.into();
        bd.RenderTarget[0].SrcBlend = D3D11_BLEND_ONE;
        bd.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
        bd.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
        bd.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
        bd.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_INV_SRC_ALPHA;
        bd.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
        bd.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
        let mut blend_pma = None;
        unsafe { device.CreateBlendState(&bd, Some(&mut blend_pma))?; }

        // CRITICAL: Disable backface culling because figV flips Y axis (CW->CCW).
        let rd = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: D3D11_CULL_NONE,
            DepthClipEnable: false.into(),
            ScissorEnable: false.into(),
            MultisampleEnable: false.into(),
            AntialiasedLineEnable: false.into(),
            ..Default::default()
        };
        let mut rasterizer = None;
        unsafe { device.CreateRasterizerState(&rd, Some(&mut rasterizer))?; }

        let sd = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut sampler = None;
        unsafe { device.CreateSamplerState(&sd, Some(&mut sampler))?; }

        let cb_uniforms = create_cb(&device, std::mem::size_of::<Uniforms>())?;
        let cb_fw = create_cb(&device, std::mem::size_of::<FireworkUniforms>())?;

        let flake_pso = create_pipeline(&device, FLAKE_VS_CSO, FLAKE_PS_CSO)?;
        let pile_pso = create_pipeline(&device, PILE_VS_CSO, PILE_PS_CSO)?;
        let sprite_pso = create_pipeline(&device, SPRITE_VS_CSO, SPRITE_PS_CSO)?;
        let fig_pso = create_pipeline(&device, FIG_VS_CSO, FIG_PS_CSO)?;
        let star_pso = create_pipeline(&device, STAR_VS_CSO, STAR_PS_CSO)?;
        let label_pso = create_pipeline(&device, LABEL_VS_CSO, LABEL_PS_CSO)?;

        let moon_srv = load_jpg_srv(&device, MOON_JPG)?;
        let sky_srv = load_jpg_srv(&device, MILKYWAY_JPG)?;
        let atlas = LabelAtlas::new(&device)?;

        Ok(Self {
            device,
            ctx,
            _dcomp_dev: dcomp_dev,
            _dcomp_target: dcomp_target,
            _dcomp_visual: dcomp_visual,
            swapchain,
            rtv: Some(rtv),
            width: w,
            height: h,
            blend_pma: blend_pma.unwrap(),
            rasterizer: rasterizer.unwrap(),
            sampler: sampler.unwrap(),
            cb_uniforms,
            cb_fw,
            flake_pso,
            pile_pso,
            sprite_pso,
            fig_pso,
            star_pso,
            label_pso,
            moon_srv,
            sky_srv,
            atlas,
            b_occ: DynStructuredBuffer::new(std::mem::size_of::<V4>()),
            b_occ_win: DynStructuredBuffer::new(std::mem::size_of::<V4>()),
            b_flakes_far: DynStructuredBuffer::new(std::mem::size_of::<FlakeGPU>()),
            b_flakes_mid: DynStructuredBuffer::new(std::mem::size_of::<FlakeGPU>()),
            b_flakes_near: DynStructuredBuffer::new(std::mem::size_of::<FlakeGPU>()),
            b_piles: DynStructuredBuffer::new(std::mem::size_of::<PileGPU>()),
            b_heights: DynStructuredBuffer::new(std::mem::size_of::<f32>()),
            b_sky: DynStructuredBuffer::new(std::mem::size_of::<SpriteGPU>()),
            b_stars: DynStructuredBuffer::new(std::mem::size_of::<StarGPU>()),
            b_back: DynStructuredBuffer::new(std::mem::size_of::<SpriteGPU>()),
            b_figs: DynStructuredBuffer::new(std::mem::size_of::<FigureGPU>()),
            b_front: DynStructuredBuffer::new(std::mem::size_of::<SpriteGPU>()),
            b_glass: DynStructuredBuffer::new(std::mem::size_of::<SpriteGPU>()),
            b_labels: DynStructuredBuffer::new(std::mem::size_of::<LabelGPU>()),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(16);
        let h = height.max(16);
        if w == self.width && h == self.height {
            return;
        }
        unsafe {
            self.ctx.OMSetRenderTargets(None, None);
            self.rtv = None;
            if self.swapchain.ResizeBuffers(
                0,
                w,
                h,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                windows::Win32::Graphics::Dxgi::DXGI_SWAP_CHAIN_FLAG(0),
            ).is_ok() {
                if let Ok(new_rtv) = create_rtv(&self.device, &self.swapchain) {
                    self.rtv = Some(new_rtv);
                    self.width = w;
                    self.height = h;
                }
            }
        }
    }

    pub fn render(&mut self, f: &FrameData<'_>, sync_interval: u32) {
        let Some(ref rtv) = self.rtv else { return; };
        let ctx = &self.ctx;
        let device = &self.device;

        unsafe {
            let vp = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.width as f32,
                Height: self.height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            ctx.RSSetViewports(Some(&[vp]));
            ctx.RSSetState(&self.rasterizer);
            ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            ctx.ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 0.0]);
            ctx.OMSetBlendState(Some(&self.blend_pma), None, 0xFFFF_FFFF);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            ctx.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));

            let u = Uniforms {
                origin: f.origin,
                size: f.size,
                time: f.time,
                scale: f.scale,
                occ_n: f.occ.len() as i32,
                pad: 0,
            };
            update_cb(ctx, &self.cb_uniforms, &u);
            let fw = FireworkUniforms {
                clock: f.fw_clock,
                wind: f.fw_wind,
                pad0: 0.0,
                pad1: 0.0,
            };
            update_cb(ctx, &self.cb_fw, &fw);

            ctx.VSSetConstantBuffers(0, Some(&[Some(self.cb_uniforms.clone()), Some(self.cb_fw.clone())]));
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.cb_uniforms.clone())]));

            let fallback_occ = [V4::new(-1e5, -1e5, 0.0, 0.0)];
            let occ_slice = if f.occ.is_empty() { &fallback_occ } else { f.occ };
            let win_occ_slice = if f.win_occ.is_empty() { &fallback_occ } else { f.win_occ };
            let sky_occ_srv = self.b_occ.upload(device, ctx, occ_slice).cloned();
            let win_occ_srv = self.b_occ_win.upload(device, ctx, win_occ_slice).cloned();

            ctx.PSSetShaderResources(1, Some(&[sky_occ_srv.clone()]));
            ctx.PSSetShaderResources(2, Some(&[Some(self.moon_srv.clone()), Some(self.sky_srv.clone())]));

            // 1. Far flakes
            if !f.far_range.is_empty() && f.far_range.end <= f.flakes.len() {
                if let Some(srv) = self.b_flakes_far.upload(device, ctx, &f.flakes[f.far_range.clone()]) {
                    ctx.VSSetShader(&self.flake_pso.vs, None);
                    ctx.PSSetShader(&self.flake_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, f.far_range.len() as u32, 0, 0);
                }
            }

            // 2. Sky sprites (occluded by windows & taskbar)
            if !f.sky.is_empty() {
                let mut su = u;
                su.pad = 1;
                update_cb(ctx, &self.cb_uniforms, &su);
                if let Some(srv) = self.b_sky.upload(device, ctx, f.sky) {
                    ctx.VSSetShader(&self.sprite_pso.vs, None);
                    ctx.PSSetShader(&self.sprite_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, f.sky.len() as u32, 0, 0);
                }
                update_cb(ctx, &self.cb_uniforms, &u);
            }

            // 3. Fireworks stars
            if !f.stars.is_empty() {
                if let Some(srv) = self.b_stars.upload(device, ctx, f.stars) {
                    ctx.VSSetShader(&self.star_pso.vs, None);
                    ctx.PSSetShader(&self.star_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, (f.stars.len() * 8) as u32, 0, 0);
                }
            }

            // 4. Height-field piles (snow / petals / leaves) - occluded by full window Z-order (win_occ)
            if !f.piles.is_empty() && !f.heights.is_empty() {
                if let (Some(psrv), Some(hsrv)) = (
                    self.b_piles.upload(device, ctx, f.piles),
                    self.b_heights.upload(device, ctx, f.heights),
                ) {
                    let mut pu = u;
                    pu.occ_n = f.win_occ.len() as i32;
                    update_cb(ctx, &self.cb_uniforms, &pu);
                    ctx.VSSetShader(&self.pile_pso.vs, None);
                    ctx.PSSetShader(&self.pile_pso.ps, None);
                    ctx.PSSetShaderResources(1, Some(&[win_occ_srv.clone()]));
                    ctx.VSSetShaderResources(2, Some(&[Some(psrv.clone())]));
                    ctx.PSSetShaderResources(2, Some(&[Some(psrv.clone()), Some(hsrv.clone())]));
                    ctx.DrawInstanced(4, f.piles.len() as u32, 0, 0);
                    update_cb(ctx, &self.cb_uniforms, &u);
                    ctx.PSSetShaderResources(1, Some(&[sky_occ_srv.clone()]));
                }
            }
            // Restore moon/sky textures at t2/t3
            ctx.PSSetShaderResources(2, Some(&[Some(self.moon_srv.clone()), Some(self.sky_srv.clone())]));

            // 5. Back sprites
            if !f.back.is_empty() {
                if let Some(srv) = self.b_back.upload(device, ctx, f.back) {
                    ctx.VSSetShader(&self.sprite_pso.vs, None);
                    ctx.PSSetShader(&self.sprite_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, f.back.len() as u32, 0, 0);
                }
            }

            // 6. Residents (Snowmen, lions, rabbits, birds, frogs, squirrels, magpies, yukata kids)
            if !f.figures.is_empty() {
                if let Some(srv) = self.b_figs.upload(device, ctx, f.figures) {
                    ctx.VSSetShader(&self.fig_pso.vs, None);
                    ctx.PSSetShader(&self.fig_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, f.figures.len() as u32, 0, 0);
                }
            }

            // 7. Front sprites
            if !f.front.is_empty() {
                if let Some(srv) = self.b_front.upload(device, ctx, f.front) {
                    ctx.VSSetShader(&self.sprite_pso.vs, None);
                    ctx.PSSetShader(&self.sprite_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, f.front.len() as u32, 0, 0);
                }
            }

            // 8. Labels (countdown year, couplets, tanzaku wishes)
            if !f.labels.is_empty() {
                let inst = self.atlas.build_instances(ctx, f.labels);
                if !inst.is_empty() {
                    if let Some(srv) = self.b_labels.upload(device, ctx, &inst) {
                        ctx.VSSetShader(&self.label_pso.vs, None);
                        ctx.PSSetShader(&self.label_pso.ps, None);
                        ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                        ctx.PSSetShaderResources(2, Some(&[Some(self.atlas.srv.clone())]));
                        ctx.DrawInstanced(4, inst.len() as u32, 0, 0);
                    }
                    ctx.PSSetShaderResources(2, Some(&[Some(self.moon_srv.clone()), Some(self.sky_srv.clone())]));
                }
            }

            // 9. Mid & Near flakes
            if !f.mid_range.is_empty() && f.mid_range.end <= f.flakes.len() {
                if let Some(srv) = self.b_flakes_mid.upload(device, ctx, &f.flakes[f.mid_range.clone()]) {
                    ctx.VSSetShader(&self.flake_pso.vs, None);
                    ctx.PSSetShader(&self.flake_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, f.mid_range.len() as u32, 0, 0);
                }
            }
            if !f.near_range.is_empty() && f.near_range.end <= f.flakes.len() {
                if let Some(srv) = self.b_flakes_near.upload(device, ctx, &f.flakes[f.near_range.clone()]) {
                    ctx.VSSetShader(&self.flake_pso.vs, None);
                    ctx.PSSetShader(&self.flake_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, f.near_range.len() as u32, 0, 0);
                }
            }

            // 10. Glass sprites (snow splats, raindrops on glass)
            if !f.glass.is_empty() {
                if let Some(srv) = self.b_glass.upload(device, ctx, f.glass) {
                    ctx.VSSetShader(&self.sprite_pso.vs, None);
                    ctx.PSSetShader(&self.sprite_pso.ps, None);
                    ctx.VSSetShaderResources(0, Some(&[Some(srv.clone())]));
                    ctx.DrawInstanced(4, f.glass.len() as u32, 0, 0);
                }
            }

            let _ = self.swapchain.Present(sync_interval, DXGI_PRESENT(0));
        }
    }
}

fn create_rtv(device: &ID3D11Device, sc: &IDXGISwapChain1) -> windows::core::Result<ID3D11RenderTargetView> {
    let bb: ID3D11Texture2D = unsafe { sc.GetBuffer(0)? };
    let mut rtv = None;
    unsafe { device.CreateRenderTargetView(&bb, None, Some(&mut rtv))?; }
    Ok(rtv.unwrap())
}

fn create_cb(device: &ID3D11Device, bytes: usize) -> windows::core::Result<ID3D11Buffer> {
    let aligned = ((bytes + 15) / 16) * 16;
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: aligned as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        ..Default::default()
    };
    let mut buf = None;
    unsafe { device.CreateBuffer(&desc, None, Some(&mut buf))?; }
    Ok(buf.unwrap())
}

unsafe fn update_cb<T>(ctx: &ID3D11DeviceContext, buf: &ID3D11Buffer, val: &T) {
    let mut mapped = std::mem::zeroed();
    if ctx.Map(buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped)).is_ok() {
        std::ptr::copy_nonoverlapping(val as *const T as *const u8, mapped.pData as *mut u8, std::mem::size_of::<T>());
        ctx.Unmap(buf, 0);
    }
}

fn create_pipeline(device: &ID3D11Device, vs_bin: &[u8], ps_bin: &[u8]) -> windows::core::Result<Pipeline> {
    let mut vs = None;
    let mut ps = None;
    unsafe {
        device.CreateVertexShader(vs_bin, None, Some(&mut vs))?;
        device.CreatePixelShader(ps_bin, None, Some(&mut ps))?;
    }
    Ok(Pipeline {
        vs: vs.unwrap(),
        ps: ps.unwrap(),
    })
}

fn load_jpg_srv(device: &ID3D11Device, bytes: &[u8]) -> windows::core::Result<ID3D11ShaderResourceView> {
    let img = image::load_from_memory(bytes)
        .expect("Failed to decode embedded texture")
        .to_rgba8();
    let (w, h) = img.dimensions();
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let init = D3D11_SUBRESOURCE_DATA {
        pSysMem: img.as_raw().as_ptr() as *const c_void,
        SysMemPitch: w * 4,
        SysMemSlicePitch: 0,
    };
    let mut tex = None;
    unsafe { device.CreateTexture2D(&desc, Some(&init), Some(&mut tex))?; }
    let tex = tex.unwrap();
    let mut srv = None;
    unsafe { device.CreateShaderResourceView(&tex, None, Some(&mut srv))?; }
    Ok(srv.unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_buffer_alignment_valid() {
        for stride in [4usize, 16, 48, 64, 80, 128] {
            for len in 1..=500usize {
                let (count, cap) = DynStructuredBuffer::calc_cap(stride, len);
                assert!(cap >= len * stride, "cap too small: stride={stride} len={len} cap={cap}");
                assert_eq!(cap % stride, 0, "cap unaligned: stride={stride} len={len} cap={cap}");
                assert_eq!(count * stride, cap, "count mismatch: stride={stride} len={len}");
            }
        }
    }

    #[test]
    fn all_cso_shaders_valid() {
        for (name, bytes) in [
            ("flake_vs", FLAKE_VS_CSO),
            ("flake_ps", FLAKE_PS_CSO),
            ("pile_vs", PILE_VS_CSO),
            ("pile_ps", PILE_PS_CSO),
            ("sprite_vs", SPRITE_VS_CSO),
            ("sprite_ps", SPRITE_PS_CSO),
            ("fig_vs", FIG_VS_CSO),
            ("fig_ps", FIG_PS_CSO),
            ("star_vs", STAR_VS_CSO),
            ("star_ps", STAR_PS_CSO),
            ("label_vs", LABEL_VS_CSO),
            ("label_ps", LABEL_PS_CSO),
        ] {
            assert!(bytes.len() > 4, "CSO too small: {name}");
            assert_eq!(&bytes[..4], b"DXBC", "CSO invalid DXBC header: {name}");
        }
    }
}
