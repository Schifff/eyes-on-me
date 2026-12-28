//! Draws the model with the graphics card into an ordinary picture. Without a usable card, for
//! example in a virtual machine, Windows' own software renderer does the same job.

use crate::vrm::{Kind, Material, Mesh, Model, Vertex};
use glam::{Mat4, Vec3, Vec4};
use std::{ffi::c_void, mem::size_of};
use tiny_skia::Pixmap;
use windows::{
    core::{s, Interface, Result, PCSTR},
    Win32::{Foundation::HWND, Graphics::{Direct3D::*, Direct3D11::*, DirectComposition::*, Dxgi::{Common::*, *}}},
};

#[cfg(test)]
const SHADERS: &str = r#"
cbuffer Frame : register(b0) { float4x4 camera; float4 light; float4 cheek; float4x4 sun; };
cbuffer Look : register(b1) { float4 color; float4 shade; float4 outline; float cutoff; float shift; float toony; float width; float blushes; float kind; float2 unused; float4 shine; float4 part; };
cbuffer Bones : register(b2) { float4x4 bones[256]; };
Texture2D lit_map : register(t0);
Texture2D shade_map : register(t1);
Texture2D relief_map : register(t2);
Texture2D shine_map : register(t3);
Texture2D<float> shadow_map : register(t4);
SamplerComparisonState shadow_sampler : register(s1);
static const int PAINTED = 0, SKIN = 1, FACE = 2, CLOTH = 3, LEATHER = 4, HAIR = 5;
SamplerState smooth_sampler : register(s0);
struct Input { float3 position : POSITION; float3 normal : NORMAL; float2 uv : TEXCOORD; uint4 joints : JOINTS; float4 weights : WEIGHTS; };
struct Point { float4 position : SV_POSITION; centroid float3 normal : NORMAL; centroid float2 uv : TEXCOORD0; centroid float3 rest : TEXCOORD1; centroid float3 world : TEXCOORD2; };

Point place(Input v, float grow) {
    float4x4 m = bones[v.joints.x] * v.weights.x + bones[v.joints.y] * v.weights.y + bones[v.joints.z] * v.weights.z + bones[v.joints.w] * v.weights.w;
    Point p;
    p.normal = normalize(mul((float3x3)m, v.normal));
    p.world = mul(m, float4(v.position, 1)).xyz + p.normal * grow;
    p.position = mul(camera, float4(p.world, 1));
    p.uv = v.uv * part.xy + part.zw; // only the filled part of the picture is kept
    p.rest = v.position;
    return p;
}
Point body_vertex(Input v) { return place(v, 0); }
Point outline_vertex(Input v) { return place(v, width); }
// Seen from the light, to know what lies in the shadow
Point shadow_vertex(Input v) {
    Point p = place(v, 0);
    p.position = mul(sun, float4(p.world, 1));
    return p;
}
void shadow_pixel(Point p) { clip(lit_map.Sample(smooth_sampler, p.uv).a - 0.5); }

// Where a picture has no holes, or they are in the depth already, the card may skip everything that is hidden, before it is painted.
#ifdef SOLID
struct Shown { float4 color : SV_Target; };
#define EARLY [earlydepthstencil]
#define SAMPLES_OF(o) unused_samples
#else
struct Shown { float4 color : SV_Target; uint samples : SV_Coverage; };
#define EARLY
#define SAMPLES_OF(o) o.samples
#endif

// Textures hold colours already multiplied by alpha. Where a picture is cut out, for example at the tips of her hair,
// only a part of the samples is painted. That makes soft edges.
float4 solid(float4 t, float4 tint, out uint samples) {
    t *= float4(tint.rgb * tint.a, tint.a);
    samples = 0xffffffff;
#ifdef SOLID
    if (cutoff > 0) t = float4(t.rgb / max(t.a, 0.001), 1);
    return t;
#endif
    if (cutoff > 0) {
        float covered = saturate((t.a - cutoff) / max(fwidth(t.a), 0.0001) + 0.5);
        clip(covered - 0.02);
        samples = (1u << (uint)ceil(covered * GetRenderTargetSampleCount())) - 1;
        t = float4(t.rgb / max(t.a, 0.001), 1);
    }
    return t;
}
// The normal with the relief of the picture. How the picture lies on her is seen from the pixels beside this one.
float3 with_relief(float3 n, float3 world, float2 uv) {
    // The third number follows from the other two, so it is not stored.
    float2 flat = relief_map.Sample(smooth_sampler, uv).xy * 2 - 1;
    float3 bump = float3(flat, sqrt(saturate(1 - dot(flat, flat))));
    float3 dx = ddx(world), dy = ddy(world);
    float2 ux = ddx(uv), uy = ddy(uv);
    float3 a = cross(dy, n), b = cross(n, dx);
    float3 t = a * ux.x + b * uy.x, u = a * ux.y + b * uy.y;
    float size = rsqrt(max(max(dot(t, t), dot(u, u)), 1e-20));
    return normalize(t * size * bump.x - u * size * bump.y + n * max(bump.z, 0.2));
}
// 1 in the light, 0 in the shadow, with a soft edge
float lit(float3 world, float3 n, float softness) {
    float4 at = mul(sun, float4(world + n * 0.007, 1));
    float2 uv = float2(at.x * 0.5 + 0.5, 0.5 - at.y * 0.5);
    static const float2 around[12] = { float2(-0.33, -0.84), float2(0.41, -0.71), float2(-0.86, -0.31), float2(-0.12, -0.25), float2(0.87, -0.27), float2(0.35, 0.05), float2(-0.55, 0.22), float2(-0.91, 0.38), float2(0.12, 0.5), float2(0.74, 0.44), float2(-0.35, 0.79), float2(0.4, 0.88) };
    float sum = 0;
    [unroll] for (int i = 0; i < 12; i++) sum += shadow_map.SampleCmpLevelZero(shadow_sampler, uv + around[i] * softness, at.z - 0.0015);
    return sum / 12;
}
// Folds and seams are painted on her clothes. This makes them stand out.
float3 with_folds(float3 n, float3 world, float height, float strength) {
    float3 dx = ddx(world), dy = ddy(world);
    float3 a = cross(dy, n), b = cross(n, dx);
    float size = dot(dx, a);
    float3 slope = sign(size) * (ddx(height) * a + ddy(height) * b);
    return normalize(max(abs(size), 1e-12) * n - clamp(strength * slope, -abs(size), abs(size)));
}
float gloss(float3 n, float power) {
    float3 between = normalize(light.xyz + float3(0, 0, -1));
    return pow(saturate(dot(n, between)), power);
}
EARLY Shown body_pixel(Point p, bool front : SV_IsFrontFace) {
    Shown o;
    uint unused_samples;
    float4 bright = solid(lit_map.Sample(smooth_sampler, p.uv), color, SAMPLES_OF(o));
    float4 dark = shade_map.Sample(smooth_sampler, p.uv);
    dark = dark / max(dark.a, 0.001) * float4(shade.rgb, 1) * bright.a;
    float3 n = normalize(p.normal) * (front ? 1 : -1);
    float facing = dot(n, light.xyz);
    int what = (int)(kind + 0.5);
    float3 seen = bright.rgb;
    float brightness = dot(bright.rgb, float3(0.3, 0.6, 0.1));
    // Her stockings and gloves are painted on her skin.
    if (what == SKIN && brightness < 0.3) what = CLOTH;
    float open = 0.5 + 0.5 * n.y; // light that comes from everywhere, but less from below

    if (what == HAIR) {
        float3 strand = with_relief(n, p.world, p.uv);
        float sunny = lerp(0.62, 1, lit(p.world, n, 0.004));
        seen *= clamp(1 + 0.9 * (dot(strand, light.xyz) - facing), 0.72, 1.2);
        seen *= lerp(0.8, 1.04, smoothstep(-0.35, 0.65, facing)) * sunny;
        float3 ring = shine_map.Sample(smooth_sampler, p.uv).rgb * shine.rgb;
        seen += ring * bright.a * saturate(0.25 + 0.75 * -strand.z) * 0.5 * sunny;
        seen += float3(0.3, 0.17, 0.12) * pow(1 - saturate(-n.z), 4) * saturate(0.4 + 0.6 * facing) * bright.a;
    } else if (what == SKIN || what == FACE) {
        bool face = what == FACE;
        float3 fine = face ? n : with_relief(n, p.world, p.uv);
        float sunny = lit(p.world, n, face ? 0.003 : 0.005);
        // A face is lit softly from the front, or every small shape would look like a wrinkle.
        float day = smoothstep(-0.35, face ? 0.35 : 0.6, dot(fine, light.xyz)) * lerp(face ? 0.25 : 0.2, 1, sunny);
        // Between light and shadow skin turns warm, not grey.
        float3 shadow_tint = float3(0.86, 0.66, 0.63), warm = float3(1.0, 0.86, 0.80);
        float3 tint = day < 0.5 ? lerp(shadow_tint, warm, day * 2) : lerp(warm, float3(1.0, 1.0, 0.998), day * 2 - 1);
        seen *= tint * lerp(0.95, 1.01, open);
        // Lips are a little wet.
        float lips = face ? smoothstep(0.22, 0.4, bright.r - bright.g) : 0;
        seen += (lips * 0.3 * gloss(n, 24) + 0.035 * gloss(fine, 10)) * sunny * bright.a;
        seen += float3(0.10, 0.05, 0.045) * pow(1 - saturate(-n.z), 3) * bright.a;
    } else if (what == CLOTH || what == LEATHER) {
        bool leather = what == LEATHER;
        float3 folded = with_folds(n, p.world, brightness, leather ? 0.02 : 0.012);
        float sunny = lit(p.world, n, 0.005);
        float day = smoothstep(-0.3, 0.9, dot(folded, light.xyz)) * lerp(0.3, 1, sunny);
        // Black cloth is never quite black: it shows its shape by what it throws back.
        seen *= lerp(float3(0.62, 0.62, 0.72), float3(1.32, 1.28, 1.28), day) * lerp(0.9, 1.05, open);
        float metal = smoothstep(0.42, 0.6, brightness);
        float edge = pow(1 - saturate(-folded.z), 3);
        float3 thrown = leather ? 0.05 * gloss(folded, 8) + 0.22 * gloss(folded, 45) : 0.045 * gloss(folded, 5) + 0.03 * gloss(folded, 18);
        thrown += metal * 0.5 * gloss(folded, 30);
        seen += thrown * float3(0.95, 0.95, 1.05) * lerp(0.35, 1, sunny) * bright.a;
        seen += float3(0.17, 0.155, 0.2) * edge * lerp(0.4, 1, saturate(0.5 + facing)) * bright.a;
    } else {
        float amount = saturate((facing - shift) / max(lerp(1, shift, toony) - shift, 0.001));
        seen = lerp(dark.rgb, bright.rgb, amount);
        // Her fringe also falls on her eyes.
        seen *= lerp(0.78, 1, lit(p.world, float3(0, 0, -1), 0.003));
    }
    // Blush: a soft pink spot on both cheeks. cheek is x, y, where she stands, strength.
    float2 from_cheek = (float2(abs(p.rest.x), p.rest.y) - cheek.xy) / float2(0.023, 0.012);
    float pink = blushes * cheek.w * 0.5 * exp(-dot(from_cheek, from_cheek)) * step(p.rest.z, 0);
    seen = lerp(seen, float3(1.0, 0.45, 0.46) * bright.a, pink);
    o.color = float4(min(seen, bright.a), bright.a);
    return o;
}
// Only the holes, for the depth that is drawn before everything else
uint holes_pixel(Point p) : SV_Coverage {
    uint samples;
    solid(lit_map.Sample(smooth_sampler, p.uv), color, samples);
    return samples;
}
Shown outline_pixel(Point p) {
    Shown o;
    uint unused_samples;
    float4 t = solid(lit_map.Sample(smooth_sampler, p.uv), color, SAMPLES_OF(o));
    o.color = float4(outline.rgb * t.a, t.a);
    return o;
}
"#;

/// Points per pixel. Every card of this generation can do it.
const SAMPLES: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC { Count: 8, Quality: 0 };
/// Points along one side of the picture that the light sees.
const SHADOW_SIZE: u32 = 2048;
/// So many pictures later the canvas may become smaller again.
const SHRINK_AFTER: u32 = 300;

/// In steps, so that breathing does not change the size.
fn room_for(needed: u32) -> u32 {
    (needed + 8).next_multiple_of(32)
}

/// So much more than needed when it has to grow
const MORE_ROOM: u32 = 96;

/// So many pictures after a change the driver is asked to give memory back.
const TIDY_AFTER: u32 = 20;
/// The size of the bone list in the shader.
pub const MAX_BONES: usize = 256;

#[repr(C)]
struct FrameData {
    camera: Mat4,
    light: Vec4,
    cheek: Vec4,
    sun: Mat4,
}

#[repr(C)]
struct Look {
    color: Vec4,
    shade: Vec4,
    outline: Vec4,
    cutoff: f32,
    shift: f32,
    toony: f32,
    width: f32,
    blushes: f32,
    kind: f32,
    unused: [f32; 2],
    shine: Vec4,
    part: Vec4,
}

struct Paint {
    look: ID3D11Buffer,
    textures: [Option<ID3D11ShaderResourceView>; 4],
    blended: bool,
    /// Only the filled part of its picture is there. Around it is nothing.
    cut: bool,
    /// Its picture has no holes.
    solid: bool,
    two_sided: bool,
    outlined: bool,
}

struct Shape {
    points: ID3D11Buffer,
    indices: ID3D11Buffer,
    bones: ID3D11Buffer,
}

/// A window that Windows fills right from the graphics card. Her picture never travels through the processor.
struct Stage {
    comp: IDCompositionDevice,
    /// The window belongs to it as long as this lives.
    _target: IDCompositionTarget,
    /// Moves everything together, and in it her shadow on the floor and she herself
    root: IDCompositionVisual,
    shadow: IDCompositionVisual,
    her: IDCompositionVisual,
    chain: Option<(IDXGISwapChain1, (u32, u32))>,
    /// The scale for which the shadow is painted, while there is one
    shadow_for: Option<f32>,
    /// Where everything was put last
    placed: Option<((i32, i32), (u32, u32))>,
}

impl Stage {
    fn new(device: &ID3D11Device, window: HWND) -> Result<Stage> {
        unsafe {
            let comp: IDCompositionDevice = DCompositionCreateDevice(&device.cast::<IDXGIDevice>()?)?;
            let target = comp.CreateTargetForHwnd(window, true)?;
            let (root, shadow, her) = (comp.CreateVisual()?, comp.CreateVisual()?, comp.CreateVisual()?);
            root.AddVisual(&shadow, false, None)?;
            root.AddVisual(&her, true, &shadow)?;
            target.SetRoot(&root)?;
            Ok(Stage { comp, _target: target, root, shadow, her, chain: None, shadow_for: None, placed: None })
        }
    }

    /// Pictures of this size
    fn chain(&mut self, device: &ID3D11Device, size: (u32, u32)) -> Result<(IDXGISwapChain1, bool)> {
        if let Some((chain, _)) = self.chain.as_ref().filter(|c| c.1 == size) {
            return Ok((chain.clone(), false));
        }
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: size.0,
            Height: size.1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        let chain = unsafe { device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent::<IDXGIFactory2>()?.CreateSwapChainForComposition(device, &desc, None)? };
        self.chain = Some((chain.clone(), size));
        Ok((chain, true))
    }

    /// Her shadow on the floor. It is painted once, and after that it only moves with her.
    fn paint_shadow(&mut self, context: &ID3D11DeviceContext, scale: Option<f32>, size: (u32, u32)) -> Result<()> {
        if self.shadow_for == scale {
            return Ok(());
        }
        unsafe {
            match scale {
                None => self.shadow.SetContent(None)?,
                Some(scale) => {
                    // Only the strip at her feet
                    let high = (24.0 * scale) as u32;
                    let mut whole = made(Pixmap::new(size.0, size.1))?;
                    crate::draw::floor_shadow(&mut whole, scale);
                    let surface = self.comp.CreateSurface(size.0, high, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_ALPHA_MODE_PREMULTIPLIED)?;
                    let mut at = windows::Win32::Foundation::POINT::default();
                    let to: ID3D11Texture2D = surface.BeginDraw(None, &mut at)?;
                    let from = &whole.data()[((size.1 - high) * size.0 * 4) as usize..];
                    let place = D3D11_BOX { left: at.x as u32, top: at.y as u32, front: 0, right: at.x as u32 + size.0, bottom: at.y as u32 + high, back: 1 };
                    context.UpdateSubresource(&to, 0, Some(&place), from.as_ptr() as *const c_void, size.0 * 4, 0);
                    surface.EndDraw()?;
                    self.shadow.SetOffsetX2(0.0)?;
                    self.shadow.SetOffsetY2((size.1 - high) as f32)?;
                    self.shadow.SetContent(&surface)?;
                }
            }
        }
        self.shadow_for = scale;
        Ok(())
    }
}

/// Everything that depends on how much room she needs. It is only as large as that, not as large as the picture.
struct Canvas {
    width: u32,
    height: u32,
    smooth: ID3D11Texture2D,
    target: ID3D11RenderTargetView,
    depth: ID3D11DepthStencilView,
    /// Missing where the card shares its memory with the processor: then the result lands in `readable` at once.
    plain: Option<ID3D11Texture2D>,
    /// One is filled by the card while the other one is read.
    /// Made when it is needed first: on the stage nobody reads it.
    readable: Option<[ID3D11Texture2D; 2]>,
    /// Which one is filled next, and what is in the other one: the size of the picture, and where in it she is.
    turn: usize,
    waiting: Option<((u32, u32), Area)>,
    /// For pictures of this size
    of: (u32, u32),
    /// The most room she needed lately, and for how many pictures that has been counted.
    needed: (u32, u32),
    counted: u32,
}

pub struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    /// Each with a pixel shader for pictures with holes, and a quicker one for those without.
    body: (ID3D11VertexShader, [ID3D11PixelShader; 2]),
    outline: (ID3D11VertexShader, [ID3D11PixelShader; 2]),
    layout: ID3D11InputLayout,
    /// For whole pictures, and for those that are cut.
    samplers: [ID3D11SamplerState; 2],
    shadow: (ID3D11VertexShader, [ID3D11PixelShader; 2]),
    /// Finds out what is in front, so that nothing hidden is painted.
    depth_only: (ID3D11VertexShader, [ID3D11PixelShader; 2]),
    shadow_sampler: ID3D11SamplerState,
    /// What the light sees: to write and to read.
    shadow_map: (ID3D11DepthStencilView, ID3D11ShaderResourceView),
    blend: ID3D11BlendState,
    solid_depth: ID3D11DepthStencilState,
    /// Only what is in front, once the depth is known.
    front_depth: ID3D11DepthStencilState,
    blended_depth: ID3D11DepthStencilState,
    /// Hide the back, hide nothing, hide the front.
    sides: [ID3D11RasterizerState; 3],
    frame: ID3D11Buffer,
    paints: Vec<Paint>,
    shapes: Vec<Shape>,
    /// These points tell how much room she needs, together with the number of bones of each mesh.
    outposts: Vec<Outposts>,
    /// The few that are asked first
    scouts: Vec<Outposts>,
    /// Where those were when her room was measured, that room, and for which picture size
    roomed: (Vec<glam::Vec2>, Area, (u32, u32)),
    joints: Vec<usize>,
    /// Where they are in this moment, and where they were in the last picture.
    posts: Vec<glam::Vec2>,
    posts_drawn: Vec<glam::Vec2>,
    /// Where they were when the light last looked, and with which picture size.
    posts_lit: Vec<glam::Vec2>,
    lit_for: Option<(u32, u32)>,
    /// Where the light stood then, and where she did
    sun: (Mat4, f32),
    measured: bool,
    /// Mesh and part, in drawing order.
    order: Vec<(usize, usize)>,
    canvas: Option<Canvas>,
    stage: Option<Stage>,
    /// Her textures are fine enough for this height.
    pub seen_at: f32,
    /// Pictures since something was loaded or changed its size.
    drawn: u32,
    /// Do not wait for the card: `draw` gives the picture from the time before.
    pub ahead: bool,
    /// Time stamps between the steps of a picture, for `where_the_time_goes`.
    #[cfg(test)]
    stamps: Vec<ID3D11Query>,
    #[cfg(test)]
    all_of_it: bool,
}

/// Takes the object that a Direct3D call has just created.
fn made<T>(slot: Option<T>) -> Result<T> {
    slot.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

/// Every program for the card: its name, its kind, and whether it is the quick one for pictures without holes.
const PROGRAMS: [(&str, &str, bool); 11] = [
    ("body_vertex", "vs_5_0", false),
    ("body_pixel", "ps_5_0", false),
    ("body_pixel", "ps_5_0", true),
    ("outline_vertex", "vs_5_0", false),
    ("outline_pixel", "ps_5_0", false),
    ("outline_pixel", "ps_5_0", true),
    ("shadow_vertex", "vs_5_0", false),
    ("shadow_pixel", "ps_5_0", false),
    ("shadow_pixel", "ps_5_0", true),
    ("holes_pixel", "ps_5_0", false),
    ("holes_pixel", "ps_5_0", true),
];

/// All of them, already compiled, because that takes two seconds. First a mark of the source they were made from, then
/// each with its length. After changing SHADERS: cargo test pack_shaders -- --ignored
static PACKED: &[u8] = include_bytes!("../model/shaders.bin");

#[cfg(test)]
fn mark_of_source() -> u64 {
    SHADERS.bytes().filter(|b| *b != b'\r').fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

fn program(entry: &str, target: &str, solid: bool) -> Result<&'static [u8]> {
    let wanted = PROGRAMS.iter().position(|p| *p == (entry, target, solid));
    let mut rest = PACKED.get(8..).unwrap_or_default();
    let mut next = || {
        let (len, more) = rest.split_first_chunk::<4>()?;
        let (code, more) = more.split_at_checked(u32::from_le_bytes(*len) as usize)?;
        rest = more;
        Some(code)
    };
    made(wanted.and_then(|i| (0..=i).map(|_| next()).last().flatten()))
}

#[cfg(test)]
fn compile(entry: &str, target: &str, solid: bool) -> Result<ID3DBlob> {
    use windows::Win32::Graphics::Direct3D::Fxc::*;
    let (entry, target) = (format!("{entry}\0"), format!("{target}\0"));
    let (entry, target) = (PCSTR(entry.as_ptr()), PCSTR(target.as_ptr()));
    let words = [D3D_SHADER_MACRO { Name: s!("SOLID"), Definition: s!("1") }, D3D_SHADER_MACRO::default()];
    let (mut code, mut errors) = (None, None);
    unsafe {
        D3DCompile(SHADERS.as_ptr() as *const c_void, SHADERS.len(), None, solid.then_some(words.as_ptr()), None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors))?;
    }
    made(code)
}

#[cfg(test)]
fn bytes(blob: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) }
}

fn buffer<T>(device: &ID3D11Device, data: &[T], kind: D3D11_BIND_FLAG) -> Result<ID3D11Buffer> {
    let desc = D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of_val(data) as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: kind.0 as u32, ..Default::default() };
    let data = D3D11_SUBRESOURCE_DATA { pSysMem: data.as_ptr() as *const c_void, ..Default::default() };
    let mut out = None;
    unsafe { device.CreateBuffer(&desc, Some(&data), Some(&mut out))? };
    made(out)
}

/// Everything is handed over at once, with the smaller versions for when she is far away. So the driver needs no
/// second copy to work on.
fn texture(device: &ID3D11Device, map: &Pixmap, relief: bool) -> Result<ID3D11ShaderResourceView> {
    let smaller: Vec<Pixmap> = std::iter::successors(crate::vrm::half(map), crate::vrm::half).collect();
    let size = if relief { 2 } else { 4 };
    let flat: Vec<Vec<u8>> = if relief { std::iter::once(map).chain(&smaller).map(|m| m.data().chunks_exact(4).flat_map(|p| [p[0], p[1]]).collect()).collect() } else { Vec::new() };
    let data = |(i, m): (usize, &Pixmap)| D3D11_SUBRESOURCE_DATA { pSysMem: flat.get(i).map_or(m.data().as_ptr(), |f| f.as_ptr()) as *const c_void, SysMemPitch: m.width() * size, SysMemSlicePitch: 0 };
    let levels: Vec<_> = std::iter::once(map).chain(&smaller).enumerate().map(data).collect();
    let desc = D3D11_TEXTURE2D_DESC {
        Width: map.width(),
        Height: map.height(),
        MipLevels: levels.len() as u32,
        ArraySize: 1,
        Format: if relief { DXGI_FORMAT_R8G8_UNORM } else { DXGI_FORMAT_R8G8B8A8_UNORM },
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let (mut texture, mut view) = (None, None);
    unsafe {
        device.CreateTexture2D(&desc, Some(levels.as_ptr()), Some(&mut texture))?;
        device.CreateShaderResourceView(&made(texture)?, None, Some(&mut view))?;
    }
    made(view)
}

/// How many points of this picture lie on one point of the screen, where it is seen largest, along one side. From 2 on
/// its finest version is never looked at. A small part of the surface may be a little below that.
fn fineness(model: &Model, texture: usize, map: &Pixmap, pixels_per_metre: f32) -> f32 {
    let size = glam::Vec2::new(map.width() as f32, map.height() as f32);
    let uses = |p: &crate::vrm::Part| { let m = &model.materials[p.material]; [m.texture, m.shade_texture, m.relief, m.shine].contains(&Some(texture)) };
    let mut all: Vec<(f32, f32)> = Vec::new();
    for mesh in &model.meshes {
        for part in mesh.parts.iter().filter(|p| uses(p)) {
            for t in mesh.indices[part.start as usize..(part.start + part.count) as usize].chunks_exact(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| &mesh.vertices[i as usize]);
                let surface = (b.position - a.position).cross(c.position - a.position).length();
                let points = ((b.uv - a.uv) * size).perp_dot((c.uv - a.uv) * size).abs();
                if surface > 1e-9 {
                    all.push(((points / surface).sqrt() / pixels_per_metre, surface));
                }
            }
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rest = 0.02 * all.iter().map(|a| a.1).sum::<f32>();
    all.iter().find(|a| { rest -= a.1; rest < 0.0 }).map_or(0.0, |a| a.0)
}

/// Some pictures are almost empty: her clothes fill a few corners of a large sheet. Gives the filled part and where it
/// is, in steps that keep the smaller versions the same. None if there is nothing to gain.
fn filled_part(map: &Pixmap) -> Option<(Pixmap, Vec4)> {
    const STEP: usize = 64;
    let (w, h) = (map.width() as usize, map.height() as usize);
    let (mut x, mut y) = ((w, 0), (h, 0));
    for (at, _) in map.data().chunks_exact(4).enumerate().filter(|(_, p)| p[3] != 0) {
        x = (x.0.min(at % w), x.1.max(at % w + 1));
        y = (y.0.min(at / w), y.1.max(at / w + 1));
    }
    // Some empty space around it stays, for the smaller versions.
    let widen = |a: (usize, usize), all: usize| (a.0.saturating_sub(16) / STEP * STEP, (a.1 + 16).next_multiple_of(STEP).min(all));
    let ((left, right), (top, bottom)) = (widen(x, w), widen(y, h));
    if x.0 >= x.1 || w % STEP + h % STEP != 0 || (right - left) * (bottom - top) * 5 > w * h * 4 {
        return None;
    }
    let mut part = Pixmap::new((right - left) as u32, (bottom - top) as u32)?;
    for (to, from) in part.data_mut().chunks_exact_mut((right - left) * 4).zip(map.data().chunks_exact(w * 4).skip(top)) {
        to.copy_from_slice(&from[left * 4..right * 4]);
    }
    let (pw, ph) = ((right - left) as f32, (bottom - top) as f32);
    Some((part, Vec4::new(w as f32 / pw, h as f32 / ph, -(left as f32) / pw, -(top as f32) / ph)))
}

/// A few points of a mesh that stand for all of them: from every small cube one. The others are not further away than
/// `cube` in any direction.
fn outposts(mesh: &Mesh, cube: f32) -> Outposts {
    let mut seen = std::collections::HashSet::new();
    let mut out = Outposts::default();
    for v in mesh.vertices.iter().filter(|v| seen.insert((v.position / cube).floor().as_ivec3())) {
        // Most points hang on one or two bones, so the others need no work.
        let by = || v.weights.into_iter().zip(v.joints).filter(|b| b.0 > 0.0);
        out.bones.push(by().count() as u8);
        out.parts.extend(by().map(|(weight, bone)| (v.position.extend(1.0) * weight, bone)));
    }
    out
}

/// Points on her, packed closely, because they are looked at for every picture.
#[derive(Default)]
struct Outposts {
    /// How many bones hold each point
    bones: Vec<u8>,
    /// For each of these its share of the place, multiplied beforehand, and which bone it is
    parts: Vec<(Vec4, u16)>,
}

impl Outposts {
    /// Every point where these bones put it
    fn each(&self, bones: &[Mat4], mut then: impl FnMut(Vec4)) {
        let mut parts = self.parts.iter();
        for &n in &self.bones {
            let mut at = Vec4::ZERO;
            for (part, bone) in parts.by_ref().take(n as usize) {
                at += bones[*bone as usize] * *part;
            }
            then(at);
        }
    }
}

/// In metres
const CUBE: f32 = 0.02;
/// Far fewer points, which only tell whether she has moved.
const LARGE_CUBE: f32 = 0.055;
/// Until she has moved by so many points of the screen, she needs the same room.
const SAME_ROOM: f32 = 4.0;

/// A part of the picture: left, top, width and height.
type Area = (u32, u32, u32, u32);

/// What the card has been told last, so that it is not told again. Every call costs the driver time.
#[derive(Default)]
struct Told {
    mesh: std::cell::Cell<Option<usize>>,
    paint: std::cell::Cell<Option<(usize, usize)>>,
    textures: std::cell::Cell<Option<usize>>,
    cut: std::cell::Cell<Option<bool>>,
    side: std::cell::Cell<Option<usize>>,
    /// The pixel shader, by its address. 0 is none.
    shader: std::cell::Cell<Option<usize>>,
}

/// The largest distance between two places of the same point
fn furthest(a: &[glam::Vec2], b: &[glam::Vec2]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return f32::INFINITY;
    }
    a.iter().zip(b).map(|(a, b)| a.distance_squared(*b)).fold(0.0, f32::max).sqrt()
}

/// True if this is something new.
fn is_news<T: PartialEq + Copy>(told: &std::cell::Cell<Option<T>>, now: T) -> bool {
    told.replace(Some(now)) != Some(now)
}

impl Gpu {
    /// Everything that has to be set before a part is drawn: its points, what its material looks like, and, for a pixel
    /// shader that looks at them, its textures.
    unsafe fn set(&self, told: &Told, mesh: usize, material: usize, textured: bool) {
        let c = &self.context;
        let (shape, paint) = (&self.shapes[mesh], &self.paints[material]);
        if is_news(&told.mesh, mesh) {
            c.IASetVertexBuffers(0, 1, Some(&Some(shape.points.clone())), Some(&(size_of::<Vertex>() as u32)), Some(&0));
            c.IASetIndexBuffer(&shape.indices, DXGI_FORMAT_R32_UINT, 0);
        }
        if is_news(&told.paint, (mesh, material)) {
            let constants = [Some(self.frame.clone()), Some(paint.look.clone()), Some(shape.bones.clone())];
            c.VSSetConstantBuffers(0, Some(&constants));
            c.PSSetConstantBuffers(0, Some(&constants[..2]));
        }
        if textured && is_news(&told.textures, material) {
            c.PSSetShaderResources(0, Some(&paint.textures));
            if is_news(&told.cut, paint.cut) {
                c.PSSetSamplers(0, Some(&[Some(self.samplers[paint.cut as usize].clone())]));
            }
        }
    }

    unsafe fn set_shader(&self, told: &Told, shader: Option<&ID3D11PixelShader>) {
        if is_news(&told.shader, shader.map_or(0, |s| s.as_raw() as usize)) {
            self.context.PSSetShader(shader, None);
        }
    }

    unsafe fn set_side(&self, told: &Told, side: usize) {
        if is_news(&told.side, side) {
            self.context.RSSetState(&self.sides[side]);
        }
    }

    /// Nothing of her has moved by half a point since the last picture, so a new one would look the same.
    pub fn is_still(&mut self, camera: Mat4, bones: &[[Mat4; MAX_BONES]], size: (u32, u32), full_height: f32) -> bool {
        let still = self.moved(camera, bones, size, full_height) < 0.45;
        if still {
            self.measured = false; // by the next picture she will be in another pose
        }
        still
    }

    /// How far she has moved since the last picture: the largest way of any part of her, in points of the screen.
    /// Call it right before `draw`, which then need not look again.
    fn moved(&mut self, camera: Mat4, bones: &[[Mat4; MAX_BONES]], size: (u32, u32), full_height: f32) -> f32 {
        self.scout(camera, bones, size, full_height);
        self.measured = true;
        if self.canvas.as_ref().is_none_or(|c| c.of != size) {
            return f32::INFINITY;
        }
        furthest(&self.posts, &self.posts_drawn)
    }

    /// Finds out where the few points are now.
    fn scout(&mut self, camera: Mat4, bones: &[[Mat4; MAX_BONES]], (w, _): (u32, u32), full_height: f32) {
        let half = glam::Vec2::new(w as f32, -full_height) * 0.5;
        let middle = glam::Vec2::new(w as f32, full_height) * 0.5;
        self.posts.clear();
        for (points, bones) in self.scouts.iter().zip(bones) {
            points.each(bones, |at| {
                let at = camera * at;
                self.posts.push(glam::Vec2::new(at.x, at.y) / at.w.max(0.01) * half + middle);
            });
        }
    }

    /// The part of the picture that she can fill in this pose.
    fn room(&self, camera: Mat4, bones: &[[Mat4; MAX_BONES]], (w, h): (u32, u32), full_height: f32) -> Area {
        // Beside each of these points there are others, and her outline.
        // In points of the picture, for the part of her that is nearest
        let nearest = crate::draw::NEAREST;
        let more = 1.5 * CUBE / nearest * glam::Vec2::new(camera.x_axis.x.abs() * w as f32, camera.y_axis.y.abs() * full_height) * 0.5;
        let half = glam::Vec2::new(w as f32, -full_height) * 0.5;
        let middle = glam::Vec2::new(w as f32, full_height) * 0.5;
        let (mut low, mut high) = (glam::Vec2::MAX, glam::Vec2::MIN);
        for ((points, bones), mesh) in self.outposts.iter().zip(bones).zip(&self.joints) {
            let to_screen: Vec<Mat4> = bones[..*mesh].iter().map(|b| camera * *b).collect();
            let mut behind = false;
            points.each(&to_screen, |at| {
                behind |= at.w < 0.01;
                debug_assert!(at.z > 0.0 && at.z < at.w, "she reaches out of the depth: {}", at.z / at.w);
                let place = glam::Vec2::new(at.x, at.y) / at.w * half + middle;
                low = low.min(place);
                high = high.max(place);
            });
            if behind {
                return (0, 0, w, h); // behind the camera, so better all of it
            }
        }
        (low, high) = (low - more, high + more);
        if !low.is_finite() || !high.is_finite() {
            return (0, 0, w, h);
        }
        let side = |low: f32, high: f32, all: u32| {
            let from = (low.max(0.0) as u32).min(all - 1);
            (from, (high.max(0.0).ceil() as u32).clamp(from + 1, all) - from)
        };
        let ((left, width), (top, height)) = (side(low.x, high.x, w), side(low.y, high.y, h));
        (left, top, width, height)
    }

    /// `seen_at` is the height of the whole view in points, so that nothing finer than that is kept.
    pub fn new(model: &Model, file: &[u8], seen_at: f32) -> Result<Gpu> {
        Self::with_driver(model, file, seen_at, D3D_DRIVER_TYPE_HARDWARE).or_else(|_| Self::with_driver(model, file, seen_at, D3D_DRIVER_TYPE_WARP))
    }

    pub fn with_driver(model: &Model, file: &[u8], seen_at: f32, driver: D3D_DRIVER_TYPE) -> Result<Gpu> {
        let (mut device, mut context) = (None, None);
        unsafe {
            D3D11CreateDevice(None, driver, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (device, context) = (made(device)?, made(context)?);

            let shaders = |vertex: &str, pixel: &str| -> Result<_> {
                let mut v = None;
                device.CreateVertexShader(program(vertex, "vs_5_0", false)?, None, Some(&mut v))?;
                let pixel = |solid| {
                    let mut p = None;
                    device.CreatePixelShader(program(pixel, "ps_5_0", solid)?, None, Some(&mut p))?;
                    made(p)
                };
                Ok((made(v)?, [pixel(false)?, pixel(true)?]))
            };
            let body = shaders("body_vertex", "body_pixel")?;
            let outline = shaders("outline_vertex", "outline_pixel")?;
            let shadow = shaders("shadow_vertex", "shadow_pixel")?;
            let depth_only = shaders("body_vertex", "holes_pixel")?;
            let shadow_map = {
                let desc = D3D11_TEXTURE2D_DESC { Width: SHADOW_SIZE, Height: SHADOW_SIZE, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R16_TYPELESS, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BindFlags: (D3D11_BIND_DEPTH_STENCIL.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
                let (mut map, mut write, mut read) = (None, None, None);
                device.CreateTexture2D(&desc, None, Some(&mut map))?;
                let map = made(map)?;
                device.CreateDepthStencilView(&map, Some(&D3D11_DEPTH_STENCIL_VIEW_DESC { Format: DXGI_FORMAT_D16_UNORM, ViewDimension: D3D11_DSV_DIMENSION_TEXTURE2D, ..Default::default() }), Some(&mut write))?;
                let seen = D3D11_SHADER_RESOURCE_VIEW_DESC { Format: DXGI_FORMAT_R16_UNORM, ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D, Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 } } };
                device.CreateShaderResourceView(&map, Some(&seen), Some(&mut read))?;
                (made(write)?, made(read)?)
            };

            let element = |name: PCSTR, format, offset| D3D11_INPUT_ELEMENT_DESC { SemanticName: name, Format: format, AlignedByteOffset: offset as u32, InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA, ..Default::default() };
            let mut layout = None;
            device.CreateInputLayout(
                &[
                    element(s!("POSITION"), DXGI_FORMAT_R32G32B32_FLOAT, std::mem::offset_of!(Vertex, position)),
                    element(s!("NORMAL"), DXGI_FORMAT_R32G32B32_FLOAT, std::mem::offset_of!(Vertex, normal)),
                    element(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, std::mem::offset_of!(Vertex, uv)),
                    element(s!("JOINTS"), DXGI_FORMAT_R16G16B16A16_UINT, std::mem::offset_of!(Vertex, joints)),
                    element(s!("WEIGHTS"), DXGI_FORMAT_R32G32B32A32_FLOAT, std::mem::offset_of!(Vertex, weights)),
                ],
                program("body_vertex", "vs_5_0", false)?,
                Some(&mut layout),
            )?;

            let sampler = |around| {
                let mut out = None;
                device.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_ANISOTROPIC, AddressU: around, AddressV: around, AddressW: around, MaxAnisotropy: 16, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut out))?;
                made(out)
            };

            let mut shadow_sampler = None;
            // Outside of what the light sees nothing lies in the shadow.
            let border = D3D11_TEXTURE_ADDRESS_BORDER;
            device.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT, AddressU: border, AddressV: border, AddressW: border, ComparisonFunc: D3D11_COMPARISON_LESS_EQUAL, BorderColor: [1.0; 4], ..Default::default() }, Some(&mut shadow_sampler))?;

            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend = None;
            device.CreateBlendState(&blend_desc, Some(&mut blend))?;

            let depth = |write, compare| {
                let mut out = None;
                device.CreateDepthStencilState(&D3D11_DEPTH_STENCIL_DESC { DepthEnable: true.into(), DepthWriteMask: write, DepthFunc: compare, ..Default::default() }, Some(&mut out))?;
                made(out)
            };
            let side = |hidden| {
                let mut out = None;
                device.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: hidden, FrontCounterClockwise: true.into(), DepthClipEnable: true.into(), MultisampleEnable: true.into(), ..Default::default() }, Some(&mut out))?;
                made(out)
            };

            let pictures = made(crate::vrm::textures(file, model))?;
            let is_relief = |i: usize| model.materials.iter().any(|m| m.relief == Some(i));
            // With a relief or a shine it needs the whole sheet, because those have the same places.
            let may_cut = |i: usize| model.materials.iter().all(|m| m.texture != Some(i) || !matches!(m.kind, Kind::Skin | Kind::Hair)) && !is_relief(i) && !model.materials.iter().any(|m| m.shine == Some(i));
            // Some of her hair goes over the edge of its sheet and begins again on the other side.
            let in_sheet = |i: usize| model.meshes.iter().all(|mesh| mesh.parts.iter().filter(|p| model.materials[p.material].texture == Some(i)).all(|p| {
                mesh.indices[p.start as usize..(p.start + p.count) as usize].iter().map(|&v| mesh.vertices[v as usize].uv).all(|uv| uv.min_element() >= 0.0 && uv.max_element() <= 1.0)
            }));
            let parts: Vec<_> = pictures.iter().enumerate().map(|(i, t)| t.as_ref().filter(|_| may_cut(i) && in_sheet(i)).and_then(filled_part)).collect();
            #[cfg(test)]
            parts.iter().enumerate().for_each(|(i, p)| if let Some((p, _)) = p { println!("  picture {i} is cut to {}x{}", p.width(), p.height()) });
            let textures = pictures.iter().zip(&parts).enumerate().map(|(i, (t, part))| {
                let map = part.as_ref().map(|p| &p.0).or(t.as_ref());
                let Some(map) = map else { return Ok(None) };
                // What is finer than the screen is never looked at. A relief only moves the light a little.
                let mut fine = t.as_ref().map_or(0.0, |t| fineness(model, i, t, seen_at / (crate::draw::METRES * crate::draw::FULL_HEIGHT)));
                let enough = if is_relief(i) { 1.2 } else { 2.0 };
                let mut smaller = None;
                while fine >= enough && map.width() > 64 {
                    smaller = crate::vrm::half(smaller.as_ref().unwrap_or(map)).or(smaller);
                    fine /= 2.0;
                }
                texture(&device, smaller.as_ref().unwrap_or(map), is_relief(i)).map(Some)
            }).collect::<Result<Vec<_>>>()?;
            // Materials without a picture are plain white.
            let mut white = Pixmap::new(1, 1).expect("one pixel");
            white.fill(tiny_skia::Color::WHITE);
            let white = texture(&device, &white, false)?;
            let solid = |m: &Material| !m.blended && m.color.w >= 1.0 && m.texture.and_then(|t| pictures[t].as_ref()).is_none_or(|p| p.data().iter().skip(3).step_by(4).all(|&a| a == 255));
            let paint = |m: &Material| -> Result<Paint> {
                let part = m.texture.and_then(|t| parts[t].as_ref()).map(|p| p.1);
                let look = Look { color: m.color, shade: m.shade, outline: m.outline_color, cutoff: m.cutoff, shift: m.shade_shift, toony: m.shade_toony, width: m.outline, blushes: m.face as u8 as f32, kind: m.kind as u8 as f32, unused: [0.0; 2], shine: m.shine_color, part: part.unwrap_or(Vec4::new(1.0, 1.0, 0.0, 0.0)) };
                let pick = |t: Option<usize>| Some(t.and_then(|t| textures[t].as_ref()).unwrap_or(&white).clone());
                Ok(Paint { look: buffer(&device, &[look], D3D11_BIND_CONSTANT_BUFFER)?, textures: [pick(m.texture), pick(m.shade_texture), pick(m.relief), pick(m.shine)], blended: m.blended, cut: part.is_some(), solid: solid(m), two_sided: m.two_sided, outlined: m.outline > 0.0 && !m.blended })
            };
            let shape = |m: &Mesh| -> Result<Shape> {
                Ok(Shape {
                    points: buffer(&device, &m.vertices, D3D11_BIND_VERTEX_BUFFER)?,
                    indices: buffer(&device, &m.indices, D3D11_BIND_INDEX_BUFFER)?,
                    bones: buffer(&device, &[Mat4::IDENTITY; MAX_BONES], D3D11_BIND_CONSTANT_BUFFER)?,
                })
            };
            let mut order: Vec<_> = model.meshes.iter().enumerate().flat_map(|(m, mesh)| (0..mesh.parts.len()).map(move |p| (m, p))).collect();
            // What has no holes comes first, because it hides the rest cheaply.
            order.sort_by_key(|&(m, p)| {
                let material = &model.materials[model.meshes[m].parts[p].material];
                (material.blended, !solid(material), material.order)
            });

            Ok(Gpu {
                body,
                outline,
                layout: made(layout)?,
                samplers: [sampler(D3D11_TEXTURE_ADDRESS_WRAP)?, sampler(D3D11_TEXTURE_ADDRESS_BORDER)?],
                shadow,
                depth_only,
                shadow_sampler: made(shadow_sampler)?,
                shadow_map,
                blend: made(blend)?,
                solid_depth: depth(D3D11_DEPTH_WRITE_MASK_ALL, D3D11_COMPARISON_LESS_EQUAL)?,
                front_depth: depth(D3D11_DEPTH_WRITE_MASK_ZERO, D3D11_COMPARISON_EQUAL)?,
                blended_depth: depth(D3D11_DEPTH_WRITE_MASK_ZERO, D3D11_COMPARISON_LESS_EQUAL)?,
                sides: [side(D3D11_CULL_BACK)?, side(D3D11_CULL_NONE)?, side(D3D11_CULL_FRONT)?],
                frame: buffer(&device, &[FrameData { camera: Mat4::IDENTITY, light: Vec4::ZERO, cheek: Vec4::ZERO, sun: Mat4::IDENTITY }], D3D11_BIND_CONSTANT_BUFFER)?,
                paints: model.materials.iter().map(paint).collect::<Result<_>>()?,
                shapes: model.meshes.iter().map(shape).collect::<Result<_>>()?,
                outposts: model.meshes.iter().map(|m| outposts(m, CUBE)).collect(),
                scouts: model.meshes.iter().map(|m| outposts(m, LARGE_CUBE)).collect(),
                roomed: (Vec::new(), (0, 0, 0, 0), (0, 0)),
                joints: model.meshes.iter().map(|m| m.joints.len()).collect(),
                order,
                posts: Vec::new(),
                posts_drawn: Vec::new(),
                posts_lit: Vec::new(),
                lit_for: None,
                sun: (Mat4::IDENTITY, 0.0),
                measured: false,
                canvas: None,
                stage: None,
                seen_at,
                drawn: 0,
                ahead: false,
                #[cfg(test)]
                stamps: Vec::new(),
                #[cfg(test)]
                all_of_it: false,
                device,
                context,
            })
        }
    }

    /// The old canvas is only free once the card has finished with it. Otherwise there would be two for a moment.
    fn let_go(&self) {
        unsafe {
            self.context.ClearState();
            let mut done = None;
            if self.device.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut done)).is_err() {
                return;
            }
            let Some(done) = done else { return };
            self.context.End(&done);
            self.context.Flush();
            let began = std::time::Instant::now();
            // S_FALSE means "not yet", and looks like success. Then nothing has been written.
            let mut ready = 0i32;
            while ready == 0 && began.elapsed().as_millis() < 20 {
                let _ = self.context.GetData(&done, Some(&mut ready as *mut _ as *mut c_void), 4, 0);
                std::thread::yield_now();
            }
        }
    }

    /// The driver keeps what it needed for loading, and canvases that are gone. This asks it to give that back.
    fn tidy(&self) {
        unsafe {
            self.context.ClearState();
            self.context.Flush();
            if let Ok(device) = self.device.cast::<IDXGIDevice3>() {
                device.Trim();
            }
        }
    }

    fn canvas(&mut self, of: (u32, u32), needed: (u32, u32)) -> Result<()> {
        if let Some(c) = self.canvas.as_mut().filter(|c| c.of == of) {
            c.needed = (c.needed.0.max(needed.0), c.needed.1.max(needed.1));
            c.counted += 1;
            let fits = c.width >= needed.0 && c.height >= needed.1;
            // After a wide movement it stays large for a while, but not for hours.
            let too_large = c.counted >= SHRINK_AFTER && (c.width * c.height) as f32 > 1.3 * (room_for(c.needed.0) * room_for(c.needed.1)) as f32;
            if c.counted >= SHRINK_AFTER {
                (c.counted, c.needed) = (0, needed);
            }
            if fits && !too_large {
                return Ok(());
            }
        }
        // Growing, it keeps the size it has in the other direction. An arm that goes up will go further up, so there is
        // more room than needed now, or it would be replaced several times in a row.
        let before = self.canvas.take().filter(|c| c.of == of && (c.width < needed.0 || c.height < needed.1)).map_or((0, 0), |c| (c.width, c.height));
        let grown = |needed: u32, before: u32, all: u32| if before > 0 && needed > before { room_for((needed + MORE_ROOM).min(all)) } else { room_for(needed).max(before) };
        let (width, height) = (grown(needed.0, before.0, of.0), grown(needed.1, before.1, of.1));
        self.let_go();
        self.drawn = 0;
        let texture = |format, samples, bind: i32, usage, cpu: i32| {
            let desc = D3D11_TEXTURE2D_DESC { Width: width, Height: height, MipLevels: 1, ArraySize: 1, Format: format, SampleDesc: samples, Usage: usage, BindFlags: bind as u32, CPUAccessFlags: cpu as u32, MiscFlags: 0 };
            let mut out = None;
            unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut out))? };
            made(out)
        };
        let smooth = texture(DXGI_FORMAT_R8G8B8A8_UNORM, SAMPLES, D3D11_BIND_RENDER_TARGET.0, D3D11_USAGE_DEFAULT, 0)?;
        let depth = texture(DXGI_FORMAT_D16_UNORM, SAMPLES, D3D11_BIND_DEPTH_STENCIL.0, D3D11_USAGE_DEFAULT, 0)?;
        let (mut target, mut depth_view) = (None, None);
        unsafe {
            self.device.CreateRenderTargetView(&smooth, None, Some(&mut target))?;
            self.device.CreateDepthStencilView(&depth, None, Some(&mut depth_view))?;
        }
        self.canvas = Some(Canvas {
            width,
            height,
            target: made(target)?,
            depth: made(depth_view)?,
            plain: None,
            readable: None,
            turn: 0,
            waiting: None,
            of,
            // The first pose is often not the usual one, so it does not count, and she looks again soon.
            needed: if before == (0, 0) { (0, 0) } else { needed },
            counted: if before == (0, 0) { SHRINK_AFTER - 40 } else { 0 },
            smooth,
        });
        Ok(())
    }

    /// What is needed to read a picture back.
    fn make_readable(&self, canvas: &mut Canvas) -> Result<[ID3D11Texture2D; 2]> {
        if let Some(readable) = &canvas.readable {
            return Ok(readable.clone());
        }
        let (width, height) = (canvas.width, canvas.height);
        let texture = |usage, cpu: i32| {
            let desc = D3D11_TEXTURE2D_DESC { Width: width, Height: height, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R8G8B8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: usage, BindFlags: 0, CPUAccessFlags: cpu as u32, MiscFlags: 0 };
            let mut out = None;
            unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut out))? };
            made(out)
        };
        let shared = || self.shared_picture(width, height);
        let readable = match shared() {
            Ok(first) => [first, shared()?],
            Err(_) => {
                canvas.plain = Some(texture(D3D11_USAGE_DEFAULT, 0)?);
                let staging = || texture(D3D11_USAGE_STAGING, D3D11_CPU_ACCESS_READ.0);
                [staging()?, staging()?]
            }
        };
        canvas.readable = Some(readable.clone());
        Ok(readable)
    }

    /// From now on she appears in this window, without a detour. Not every PC can do that.
    pub fn appear_in(&mut self, window: windows_sys::Win32::Foundation::HWND) -> Result<()> {
        self.stage = Some(Stage::new(&self.device, HWND(window))?);
        Ok(())
    }

    pub fn is_on_stage(&self) -> bool {
        self.stage.is_some()
    }

    /// Draws her on the stage. `at` is where the picture of this size lies in the window, and `shadow` the scale of the
    /// shadow on the floor.
    #[allow(clippy::too_many_arguments)]
    pub fn perform(&mut self, model: &Model, camera: Mat4, light: Vec3, cheek: Vec4, bones: &[[Mat4; MAX_BONES]], size: (u32, u32), full_height: f32, at: (i32, i32), shadow: Option<f32>) -> Result<()> {
        let (canvas, area) = self.render(model, camera, light, cheek, bones, size, full_height)?;
        let mut stage = made(self.stage.take())?;
        let result = (|| unsafe {
            let (chain, new) = stage.chain(&self.device, (canvas.width, canvas.height))?;
            let to: ID3D11Texture2D = chain.GetBuffer(0)?;
            self.context.ResolveSubresource(&to, 0, &canvas.smooth, 0, DXGI_FORMAT_R8G8B8A8_UNORM);
            self.stamp(4);
            let had_shadow = stage.shadow_for;
            stage.paint_shadow(&self.context, shadow, size)?;
            crate::journal::cost("  present", || chain.Present(0, DXGI_PRESENT(0))).ok()?;
            if new {
                stage.her.SetContent(&chain)?;
            }
            // Standing in her place, only the picture is new, and Windows knows that already.
            let place = (at, (area.0, area.1));
            if new || had_shadow != shadow || stage.placed != Some(place) {
                stage.root.SetOffsetX2(at.0 as f32)?;
                stage.root.SetOffsetY2(at.1 as f32)?;
                stage.her.SetOffsetX2(area.0 as f32)?;
                stage.her.SetOffsetY2(area.1 as f32)?;
                crate::journal::cost("  commit", || stage.comp.Commit())?;
                stage.placed = Some(place);
            }
            self.device.GetDeviceRemovedReason()
        })();
        self.stage = Some(stage);
        self.canvas = Some(canvas);
        result
    }

    /// A picture that both the card and the processor can reach. Only cards without memory of their own have that.
    fn shared_picture(&self, width: u32, height: u32) -> Result<ID3D11Texture2D> {
        let mut options = D3D11_FEATURE_DATA_D3D11_OPTIONS2::default();
        unsafe {
            self.device.CheckFeatureSupport(D3D11_FEATURE_D3D11_OPTIONS2, &mut options as *mut _ as *mut c_void, size_of::<D3D11_FEATURE_DATA_D3D11_OPTIONS2>() as u32)?;
            if !options.UnifiedMemoryArchitecture.as_bool() || !options.MapOnDefaultTextures.as_bool() {
                return Err(windows::Win32::Foundation::E_NOTIMPL.into());
            }
            let desc = D3D11_TEXTURE2D_DESC1 {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: 0, // rows can only lie one after the other if no shader reads them
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
                TextureLayout: D3D11_TEXTURE_LAYOUT_ROW_MAJOR,
            };
            let mut out = None;
            self.device.cast::<ID3D11Device3>()?.CreateTexture2D1(&desc, None, Some(&mut out))?;
            made(out)?.cast()
        }
    }

    /// Replaces the points of a mesh, after the face has changed.
    pub fn reshape(&self, mesh: usize, points: &[Vertex]) {
        unsafe { self.context.UpdateSubresource(&self.shapes[mesh].points, 0, None, points.as_ptr() as *const c_void, 0, 0) };
    }

    /// Draws her into `map`. `full_height` is the height of the whole view: a shorter map shows its top.
    /// True if the picture is the one from the time before.
    pub fn draw(&mut self, model: &Model, camera: Mat4, light: Vec3, cheek: Vec4, bones: &[[Mat4; MAX_BONES]], map: &mut Pixmap, full_height: f32) -> Result<bool> {
        let size = (map.width(), map.height());
        let (mut canvas, area) = self.render(model, camera, light, cheek, bones, size, full_height)?;
        let readable = self.make_readable(&mut canvas)?;
        let c = &self.context;
        unsafe {
            let result = &readable[canvas.turn];
            c.ResolveSubresource(canvas.plain.as_ref().unwrap_or(result), 0, &canvas.smooth, 0, DXGI_FORMAT_R8G8B8A8_UNORM);
            if let Some(plain) = &canvas.plain {
                c.CopyResource(result, plain);
            }
            self.stamp(4);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            let before = canvas.waiting.filter(|w| self.ahead && w.0 == size);
            let late = before.is_some();
            let from = &readable[if late { 1 - canvas.turn } else { canvas.turn }];
            canvas.turn = 1 - canvas.turn;
            canvas.waiting = Some((size, area));
            if late {
                c.Flush(); // the card begins now, not when somebody asks for the picture
            }
            c.Map(from, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let (left, top, width, height) = before.map_or(area, |b| b.1);
            let (left, right) = (left as usize * 4, (left + width).min(size.0) as usize * 4);
            for (y, to) in map.data_mut().chunks_exact_mut(size.0 as usize * 4).enumerate() {
                match (y as u32).checked_sub(top).filter(|y| *y < height) {
                    Some(y) => {
                        let pixels = (mapped.pData as *const u8).add(y as usize * mapped.RowPitch as usize);
                        std::ptr::copy_nonoverlapping(pixels, to[left..right].as_mut_ptr(), right - left);
                        to[..left].fill(0);
                        to[right..].fill(0);
                    }
                    None => to.fill(0),
                }
            }
            c.Unmap(from, 0);
            self.canvas = Some(canvas);
            self.device.GetDeviceRemovedReason().map(|_| late)
        }
    }

    /// Draws her on a canvas, with 8 points for each one that is shown. Gives the canvas and where it lies in the picture.
    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, model: &Model, camera: Mat4, light: Vec3, cheek: Vec4, bones: &[[Mat4; MAX_BONES]], size: (u32, u32), full_height: f32) -> Result<(Canvas, Area)> {
        if !std::mem::take(&mut self.measured) {
            self.scout(camera, bones, size, full_height);
        }
        if self.roomed.2 != size || furthest(&self.posts, &self.roomed.0) >= SAME_ROOM {
            let room = self.room(camera, bones, size, full_height);
            self.roomed.0.clone_from(&self.posts);
            (self.roomed.1, self.roomed.2) = (room, size);
        }
        let room = self.roomed.1;
        std::mem::swap(&mut self.posts, &mut self.posts_drawn);
        // While she only breathes, her shadows move by less than a point. Then the ones from before are good enough.
        let same_light = self.lit_for == Some(size) && (cheek.z - self.sun.1).abs() < 0.001 && furthest(&self.posts_drawn, &self.posts_lit) < 1.0;
        if !same_light {
            self.posts_lit.clone_from(&self.posts_drawn);
            self.lit_for = Some(size);
        }
        #[cfg(test)]
        let room = if self.all_of_it { (0, 0, size.0, size.1) } else { room };
        self.canvas(size, (room.2, room.3))?;
        self.drawn = self.drawn.saturating_add(1);
        if self.drawn == TIDY_AFTER {
            self.tidy(); // now the card is done with everything from before
        }
        let canvas = made(self.canvas.take())?;
        // Where the canvas lies in the picture: around her. It may reach over the edges. The card works in blocks of points,
        // and only in steps of whole blocks every point stays exactly the same.
        let place = |from: u32, needed: u32, canvas: u32| from.saturating_sub((canvas - needed) / 2) / 8 * 8;
        let area: Area = (place(room.0, room.2, canvas.width), place(room.1, room.3, canvas.height), canvas.width, canvas.height);
        let c = &self.context;
        unsafe {
            let light = light.normalize();
            let middle = Vec3::new(cheek.z, 0.85, 0.0);
            if !same_light {
                self.sun = (Mat4::orthographic_rh(-1.05, 1.05, -1.05, 1.05, 0.1, 6.0) * Mat4::look_at_rh(middle + light * 3.0, middle, Vec3::Y), cheek.z);
            }
            let sun = self.sun.0;
            let data = FrameData { camera, light: light.extend(0.0), cheek, sun };
            c.UpdateSubresource(&self.frame, 0, None, &data as *const _ as *const c_void, 0, 0);
            for (shape, bones) in self.shapes.iter().zip(bones) {
                c.UpdateSubresource(&shape.bones, 0, None, bones.as_ptr() as *const c_void, 0, 0);
            }
            self.stamp(0);
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(&self.layout);
            c.PSSetSamplers(1, Some(&[Some(self.shadow_sampler.clone())]));
            c.OMSetDepthStencilState(&self.solid_depth, 0);
            let told = Told::default();
            if !same_light {
                // First what the light sees
                c.PSSetShaderResources(4, Some(&[None]));
                c.ClearDepthStencilView(&self.shadow_map.0, D3D11_CLEAR_DEPTH.0 as u32, 1.0, 0);
                c.OMSetRenderTargets(None, &self.shadow_map.0);
                c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: SHADOW_SIZE as f32, Height: SHADOW_SIZE as f32, MaxDepth: 1.0, ..Default::default() }]));
                c.VSSetShader(&self.shadow.0, None);
                c.RSSetState(&self.sides[1]);
                for &(m, p) in &self.order {
                    let part = &model.meshes[m].parts[p];
                    let paint = &self.paints[part.material];
                    if paint.blended {
                        continue;
                    }
                    self.set(&told, m, part.material, !paint.solid);
                    self.set_shader(&told, (!paint.solid).then_some(&self.shadow.1[0])); // without holes only its depth matters
                    c.DrawIndexed(part.count, part.start, 0);
                }
            }
            self.stamp(1);
            c.ClearRenderTargetView(&canvas.target, &[0.0; 4]);
            c.ClearDepthStencilView(&canvas.depth, D3D11_CLEAR_DEPTH.0 as u32, 1.0, 0);
            c.OMSetRenderTargets(Some(&[Some(canvas.target.clone())]), &canvas.depth);
            c.OMSetBlendState(&self.blend, None, u32::MAX);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: -(area.0 as f32), TopLeftY: -(area.1 as f32), Width: size.0 as f32, Height: full_height, MinDepth: 0.0, MaxDepth: 1.0 }]));
            c.PSSetShaderResources(4, Some(&[Some(self.shadow_map.1.clone())]));
            self.stamp(2);
            told.side.set(None);
            // The same vertex shader as below, or the depth would not be exactly the same.
            c.VSSetShader(&self.body.0, None);
            for &(m, p) in &self.order {
                let part = &model.meshes[m].parts[p];
                let paint = &self.paints[part.material];
                if paint.blended {
                    continue;
                }
                self.set(&told, m, part.material, !paint.solid);
                self.set_shader(&told, (!paint.solid).then_some(&self.depth_only.1[0]));
                self.set_side(&told, paint.two_sided as usize);
                c.DrawIndexed(part.count, part.start, 0);
            }
            // Now everything that is in front, then the outlines, and what lets something shine through at the end.
            for (blended, outlines) in [(false, false), (false, true), (true, false)] {
                let (shaders, depth) = match (blended, outlines) {
                    (true, _) => (&self.body, &self.blended_depth),
                    (_, true) => (&self.outline, &self.solid_depth),
                    _ => (&self.body, &self.front_depth),
                };
                c.VSSetShader(&shaders.0, None);
                c.OMSetDepthStencilState(depth, 0);
                for &(m, p) in &self.order {
                    let part = &model.meshes[m].parts[p];
                    let paint = &self.paints[part.material];
                    if paint.blended != blended || outlines && !paint.outlined {
                        continue;
                    }
                    self.set(&told, m, part.material, true);
                    self.set_shader(&told, Some(&shaders.1[(!outlines || paint.solid) as usize]));
                    self.set_side(&told, if outlines { 2 } else { paint.two_sided as usize });
                    c.DrawIndexed(part.count, part.start, 0);
                }
            }
            self.stamp(3);
        }
        Ok((canvas, area))
    }

    #[cfg(test)]
    fn stamp(&self, at: usize) {
        if let Some(stamp) = self.stamps.get(at) {
            unsafe { self.context.End(stamp) };
        }
    }

    #[cfg(not(test))]
    fn stamp(&self, _: usize) {}

    #[cfg(test)]
    pub fn is_software(&self) -> bool {
        let name = || unsafe { self.device.cast::<IDXGIDevice>()?.GetAdapter()?.GetDesc() };
        name().is_ok_and(|d| d.VendorId == 0x1414) // Microsoft
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the memory goes. Run with: cargo test memory_use -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn memory_use() {
        use windows_sys::Win32::System::{ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX}, Threading::GetCurrentProcess};
        let used = || unsafe {
            let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
            K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
            m.PrivateUsage as f64 / 1e6
        };
        let mut last = used();
        let mut step = |name: &str| { let now = used(); println!("{name}: {:+.0} MB, together {now:.0} MB", now - last); last = now; };
        let file = include_bytes!("../model/companion.vrm");
        let model = crate::vrm::load(file).unwrap();
        step("the model");
        let body = crate::body::Body::new(model).unwrap();
        step("her body");
        let pictures = crate::vrm::textures(file, &body.model).unwrap();
        println!("  pictures: {:?}", pictures.iter().flatten().map(|p| (p.width(), p.height())).collect::<Vec<_>>());
        step("her pictures, unpacked");
        drop(pictures);
        step("given back");
        let (mut device, mut context) = (None, None);
        unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_SINGLETHREADED, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)).unwrap() };
        step("an empty connection to the card");
        drop((device, context));
        step("given back");
        let mut gpu = Gpu::new(&body.model, file, 1528.0).unwrap();
        step("ready to draw");
        for (name, height) in [("in her corner", 857), ("at full height", 1528), ("in her corner again", 857)] {
            let mut map = Pixmap::new(745, height).unwrap();
            for _ in 0..30 {
                gpu.draw(&body.model, crate::draw::camera(745.0, 1528.0, 0.0), crate::draw::LIGHT, body.cheek(), &body.bones, &mut map, 1528.0).unwrap();
            }
            step(name);
        }
    }

    /// What one picture costs, in her corner and at full height. `CPU` is the work of this thread, the rest is waiting
    /// for the card. Run with: cargo test drawing_cost -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn drawing_cost() {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
        let cpu = || unsafe {
            let mut t: [windows_sys::Win32::Foundation::FILETIME; 4] = std::mem::zeroed();
            let [a, b, kernel, user] = &mut t;
            GetThreadTimes(GetCurrentThread(), a, b, kernel, user);
            let ms = |f: &windows_sys::Win32::Foundation::FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 10_000.0;
            ms(kernel) + ms(user)
        };
        let file = include_bytes!("../model/companion.vrm");
        let mut body = crate::body::Body::new(crate::vrm::load(file).unwrap()).unwrap();
        for _ in 0..60 {
            body.rest_for_test();
        }
        let mut gpu = Gpu::new(&body.model, file, 1528.0).unwrap();
        for (name, height) in [("corner", 857), ("full height", 1528)] {
            let mut map = Pixmap::new(745, height).unwrap();
            let camera = crate::draw::camera(745.0, 1528.0, body.place);
            let mut draw = |gpu: &mut Gpu| gpu.draw(&body.model, camera, crate::draw::LIGHT, body.cheek(), &body.bones, &mut map, 1528.0).unwrap();
            (0..20).for_each(|_| { draw(&mut gpu); });
            let (began, before) = (std::time::Instant::now(), cpu());
            const PICTURES: usize = 300;
            (0..PICTURES).for_each(|_| { draw(&mut gpu); });
            println!("{name}: {:.2} ms, of that CPU {:.2} ms", began.elapsed().as_secs_f64() * 1000.0 / PICTURES as f64, (cpu() - before) / PICTURES as f64);
            map.save_png(format!("target/cost-{height}.png")).unwrap();
        }
    }

    /// Cycles for a picture as she is really shown: moving, on a stage. Each number is the middle of many.
    /// Run with: cargo test cycles_on_stage -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn cycles_on_stage() {
        use windows_sys::{core::w, Win32::{System::{Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime}, UI::WindowsAndMessaging::*}};
        let cycles = || unsafe { let mut t = 0; QueryThreadCycleTime(GetCurrentThread(), &mut t); t };
        crate::body::forget_tiny_numbers(); // as in the real program
        let file = include_bytes!("../model/companion.vrm");
        let mut body = crate::body::Body::new(crate::vrm::load(file).unwrap()).unwrap();
        let mut gpu = Gpu::new(&body.model, file, 1528.0).unwrap();
        unsafe {
            let none = std::ptr::null_mut();
            let window = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("STATIC"), w!(""), WS_POPUP, -3000, 0, 745, 1528, none, none, none, std::ptr::null());
            ShowWindow(window, SW_SHOWNOACTIVATE);
            gpu.appear_in(window).unwrap();
            for (name, height, pause) in [("corner", 857, 50), ("full height", 1528, 15)] {
                let mut parts = vec![Vec::new(); 3];
                for i in 0..240 {
                    let act = crate::body::Act { time: i as f32 * 0.016, ..crate::body::tests::ACT };
                    let start = cycles();
                    body.update(&act, 0.016);
                    let moved = cycles();
                    let camera = crate::draw::camera(745.0, 1528.0, body.place);
                    gpu.is_still(camera, &body.bones, (745, height), 1528.0);
                    let looked = cycles();
                    gpu.perform(&body.model, camera, crate::draw::LIGHT, body.cheek(), &body.bones, (745, height), 1528.0, (0, 0), None).unwrap();
                    let shown = cycles();
                    if i > 60 {
                        [moved - start, looked - moved, shown - looked].iter().zip(&mut parts).for_each(|(c, p)| p.push(*c));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(pause));
                }
                let middle: Vec<f64> = parts.iter_mut().map(|p| { p.sort_unstable(); p[p.len() / 2] as f64 / 1e6 }).collect();
                println!("STAGE {name}: body {:.3}, where she is {:.3}, picture {:.3}, all {:.2} million cycles", middle[0], middle[1], middle[2], middle.iter().sum::<f64>());
            }
            DestroyWindow(window);
        }
    }

    /// Processor cycles of the whole program for a picture, with the same pauses as in real life. Milliseconds say
    /// nothing here, because the clock changes. Run with: cargo test cycles_for_a_picture -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn cycles_for_a_picture() {
        use windows_sys::Win32::System::{Threading::{GetCurrentProcess, GetCurrentThread}, WindowsProgramming::{QueryProcessCycleTime, QueryThreadCycleTime}};
        let cycles = || unsafe { let (mut p, mut t) = (0, 0); QueryProcessCycleTime(GetCurrentProcess(), &mut p); QueryThreadCycleTime(GetCurrentThread(), &mut t); (p, t) };
        let file = include_bytes!("../model/companion.vrm");
        let mut body = crate::body::Body::new(crate::vrm::load(file).unwrap()).unwrap();
        (0..60).for_each(|_| body.rest_for_test());
        let mut gpu = Gpu::new(&body.model, file, 1528.0).unwrap();
        gpu.ahead = true;
        let mut map = Pixmap::new(745, 857).unwrap();
        for _ in 0..3 {
            let before = cycles();
            for _ in 0..90 {
                gpu.draw(&body.model, crate::draw::camera(745.0, 1528.0, body.place), crate::draw::LIGHT, body.cheek(), &body.bones, &mut map, 1528.0).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            let after = cycles();
            println!("CYCLES {:.2} million for a picture, {:.2} of them in this thread", (after.0 - before.0) as f64 / 90e6, (after.1 - before.1) as f64 / 90e6);
        }
    }

    /// How many pictures a second are needed so that nothing jumps further than half a point. Run with:
    /// cargo test pictures_needed -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn pictures_needed() {
        use crate::{body::{tests::ACT, Act, Gesture}, mood::Mood};
        let file = include_bytes!("../model/companion.vrm");
        let mut body = crate::body::Body::new(crate::vrm::load(file).unwrap()).unwrap();
        let posts: Vec<_> = body.model.meshes.iter().map(|m| outposts(m, CUBE)).collect();
        let lips = |t: f32| crate::voice::Lips { open: (t * 9.0).sin().abs(), wide: (t * 5.0).sin() };
        let cases: [(&str, f32, Box<dyn Fn(f32) -> Act>); 6] = [
            ("standing in the corner", 30.0, Box::new(|t| Act { time: t, ..ACT })),
            ("the same on battery", 16.0, Box::new(|t| Act { time: t, ..ACT })),
            ("angry, full height", 60.0, Box::new(|t| Act { time: t, mood: Mood::Angry, ..ACT })),
            ("angry and talking", 60.0, Box::new(move |t| Act { time: t, mood: Mood::Angry, talking: true, lips: lips(t), ..ACT })),
            ("a gesture", 60.0, Box::new(|t| Act { time: t, gesture: Some((Gesture::Lean, (t / 3.0) % 1.0)), ..ACT })),
            ("a dance", 60.0, Box::new(|t| Act { time: t, mood: Mood::Delighted, dance: Some(1), ..ACT })),
        ];
        for (name, rate, act) in cases {
            let camera = crate::draw::camera(745.0, 1528.0, 0.0);
            let mut shown: Vec<glam::Vec2> = Vec::new();
            let (mut steps, mut mesh_moves) = (Vec::new(), [0.0f32; 3]);
            let mut drawn = [0; 3];
            let limits = [0.25, 0.5, 1.0];
            let mut last = [Vec::new(), Vec::new(), Vec::new()];
            for i in 0..(rate as usize * 14) {
                body.update(&act(i as f32 / rate), 1.0 / rate);
                if i < rate as usize * 4 { continue; }
                let mut at = Vec::new();
                let mut starts = Vec::new();
                for (posts, bones) in posts.iter().zip(&body.bones) {
                    starts.push(at.len());
                    posts.each(bones, |p| {
                        let c = camera * p;
                        at.push(glam::Vec2::new(c.x / c.w * 372.5, c.y / c.w * 764.0));
                    });
                }
                let far = |a: &[glam::Vec2], b: &[glam::Vec2]| a.iter().zip(b).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
                if !shown.is_empty() {
                    steps.push(far(&at, &shown));
                    for m in 0..3 { let r = starts[m]..starts.get(m + 1).copied().unwrap_or(at.len()); mesh_moves[m] += far(&at[r.clone()], &shown[r]); }
                }
                for (k, limit) in limits.iter().enumerate() {
                    if last[k].is_empty() || far(&at, &last[k]) >= *limit { last[k] = at.clone(); drawn[k] += 1; }
                }
                shown = at;
            }
            steps.sort_by(f32::total_cmp);
            println!("NEED {name}, {rate} a second: step half {:.2}, 95% {:.2} points; by part face {:.2} body {:.2} hair {:.2}; needed for 0.25: {}, 0.5: {}, 1: {}", steps[steps.len() / 2], steps[steps.len() * 95 / 100], mesh_moves[0] / steps.len() as f32, mesh_moves[1] / steps.len() as f32, mesh_moves[2] / steps.len() as f32, drawn[0] / 10, drawn[1] / 10, drawn[2] / 10);
        }
    }

    /// What the card does in a picture, step by step. Run with: cargo test where_the_time_goes -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement, not a check"]
    fn where_the_time_goes() {
        let file = include_bytes!("../model/companion.vrm");
        let mut body = crate::body::Body::new(crate::vrm::load(file).unwrap()).unwrap();
        (0..60).for_each(|_| body.rest_for_test());
        let mut gpu = Gpu::new(&body.model, file, 1528.0).unwrap();
        let query = |kind| {
            let mut out = None;
            unsafe { gpu.device.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut out)).unwrap() };
            out.unwrap()
        };
        let clock = query(D3D11_QUERY_TIMESTAMP_DISJOINT);
        gpu.stamps = (0..5).map(|_| query(D3D11_QUERY_TIMESTAMP)).collect();
        for height in [857, 1528] {
            let mut map = Pixmap::new(745, height).unwrap();
            let mut times = vec![Vec::new(); 4];
            for i in 0..300 {
                unsafe { gpu.context.Begin(&clock) };
                gpu.draw(&body.model, crate::draw::camera(745.0, 1528.0, body.place), crate::draw::LIGHT, body.cheek(), &body.bones, &mut map, 1528.0).unwrap();
                unsafe {
                    gpu.context.End(&clock);
                    let mut speed = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
                    while gpu.context.GetData(&clock, Some(&mut speed as *mut _ as _), size_of_val(&speed) as u32, 0).is_err() || speed.Frequency == 0 {}
                    let stamps: Vec<u64> = gpu.stamps.iter().map(|s| { let mut t = 0u64; while t == 0 { let _ = gpu.context.GetData(s, Some(&mut t as *mut _ as _), 8, 0); } t }).collect();
                    if i > 50 && !speed.Disjoint.as_bool() {
                        times.iter_mut().zip(stamps.windows(2)).for_each(|(t, w)| t.push((w[1] - w[0]) as f64 * 1000.0 / speed.Frequency as f64));
                    }
                }
            }
            let middle: Vec<f64> = times.iter_mut().map(|t| { t.sort_by(f64::total_cmp); t[t.len() / 2] }).collect();
            println!("  canvas {:?}", gpu.canvas.as_ref().map(|c| (c.width, c.height, if c.plain.is_none() { "without a copy" } else { "with a copy" })));
            println!("{height}: shadows {:.2} | clear {:.2} | her {:.2} | resolve and copy {:.2} | all {:.2} ms", middle[0], middle[1], middle[2], middle[3], middle.iter().sum::<f64>());
        }
        for (i, m) in body.model.materials.iter().enumerate() {
            let triangles: u32 = body.model.meshes.iter().flat_map(|m| &m.parts).filter(|p| p.material == i).map(|p| p.count / 3).sum();
            println!("  material {i}: kind {}, order {}, cutoff {}, blended {}, two sides {}, outline {}, {triangles} triangles", m.kind as u8, m.order, m.cutoff, m.blended, m.two_sided, m.outline);
        }
        println!("  points {:?}", body.model.meshes.iter().map(|m| m.vertices.len()).collect::<Vec<_>>());
    }

    /// Whatever she does, nothing of her may be cut off, and the picture must be the same as with a canvas for all of it.
    #[test]
    fn the_canvas_always_has_room_for_her() {
        use crate::body::{Act, Gesture};
        let file = include_bytes!("../model/companion.vrm");
        let mut body = crate::body::Body::new(crate::vrm::load(file).unwrap()).unwrap();
        let mut gpu = Gpu::new(&body.model, file, 1528.0).unwrap();
        let (w, h) = (373, 764);
        let (mut small, mut large) = (Pixmap::new(w, h).unwrap(), Pixmap::new(w, h).unwrap());
        let moods = [crate::mood::Mood::Angry, crate::mood::Mood::Delighted, crate::mood::Mood::Happy];
        let (mut widest, mut most) = (0, 0);
        for (i, gesture) in [Gesture::Kiss, Gesture::Wag, Gesture::Hush].into_iter().chain(Gesture::IDLE).enumerate() {
            for part in 0..12 {
                let time = (i * 12 + part) as f32 * 0.1;
                let act = Act { time, mood: moods[i % 3], gesture: Some((gesture, part as f32 / 12.0)), speed: if i % 4 == 0 { 1.2 } else { 0.0 }, dance: (i % 3 == 1).then_some(i % 5), ..crate::body::tests::ACT };
                (0..3).for_each(|_| body.update(&act, 0.033));
                for (mesh, points) in body.new_faces() {
                    gpu.reshape(mesh, points);
                }
                let camera = crate::draw::camera(w as f32, h as f32, body.place);
                gpu.canvas = None;
                gpu.draw(&body.model, camera, crate::draw::LIGHT, body.cheek(), &body.bones, &mut small, h as f32).unwrap();
                let used = gpu.canvas.as_ref().map_or(0, |c| c.width);
                widest = widest.max(used);
                gpu.canvas = None;
                gpu.all_of_it = true;
                gpu.draw(&body.model, camera, crate::draw::LIGHT, body.cheek(), &body.bones, &mut large, h as f32).unwrap();
                gpu.all_of_it = false;
                // Rounding may change a few points a little. A hand that is cut off would be hundreds.
                let other = small.data().chunks_exact(4).zip(large.data().chunks_exact(4)).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 16)).count();
                most = most.max(other);
                assert!(other < 25, "{gesture:?} at {part} of 12, canvas {used} wide: {other} points differ");
            }
        }
        println!("{} points, of these {} are asked first", gpu.outposts.iter().map(|o| o.bones.len()).sum::<usize>(), gpu.scouts.iter().map(|o| o.bones.len()).sum::<usize>());
        println!("widest canvas {widest} of {w}, at most {most} points differ");
    }

    #[test]
    fn the_canvas_becomes_small_again_and_then_stays() {
        let file = include_bytes!("../model/companion.vrm");
        let mut body = crate::body::Body::new(crate::vrm::load(file).unwrap()).unwrap();
        let mut gpu = Gpu::new(&body.model, file, 764.0).unwrap();
        let mut map = Pixmap::new(373, 428).unwrap();
        let apart = vec![[Mat4::IDENTITY; MAX_BONES]; body.model.meshes.len()];
        let mut sizes = Vec::new();
        for i in 0..700 {
            body.rest_for_test();
            let bones = if i == 0 { &apart } else { &body.bones };
            gpu.draw(&body.model, crate::draw::camera(373.0, 764.0, body.place), crate::draw::LIGHT, body.cheek(), bones, &mut map, 764.0).unwrap();
            let width = gpu.canvas.as_ref().unwrap().width;
            if sizes.last() != Some(&width) {
                sizes.push(width);
            }
        }
        assert!(sizes.len() == 2 && sizes[1] < sizes[0], "{sizes:?}");
    }

    #[test]
    fn notices_how_far_she_has_moved() {
        let file = include_bytes!("../model/companion.vrm");
        let model = crate::vrm::load(file).unwrap();
        let mut gpu = Gpu::new(&model, file, 500.0).unwrap();
        let bones = vec![[Mat4::IDENTITY; MAX_BONES]; model.meshes.len()];
        let mut map = Pixmap::new(300, 500).unwrap();
        let camera = |x: f32| crate::draw::camera(300.0, 500.0, x);
        assert_eq!(gpu.moved(camera(0.0), &bones, (300, 500), 500.0), f32::INFINITY, "there is no picture yet");
        gpu.draw(&model, camera(0.0), Vec3::NEG_Z, Vec4::ZERO, &bones, &mut map, 500.0).unwrap();
        assert_eq!(gpu.moved(camera(0.0), &bones, (300, 500), 500.0), 0.0);
        // Many small steps count together, because each is measured from the last picture.
        let centimetre = 0.01 / crate::draw::METRES / crate::draw::FULL_HEIGHT * 500.0;
        for i in 1..=5 {
            let far = gpu.moved(camera(0.01 * i as f32), &bones, (300, 500), 500.0);
            assert!((0.8..1.4).contains(&(far / (centimetre * i as f32))), "{far} after {i} cm");
        }
        assert_eq!(gpu.moved(camera(0.0), &bones, (300, 400), 500.0), f32::INFINITY, "another size");
    }

    /// Writes model/shaders.bin. Run with: cargo test pack_shaders -- --ignored
    #[test]
    #[ignore = "writes a file"]
    fn pack_shaders() {
        let mut out = mark_of_source().to_le_bytes().to_vec();
        for (entry, target, solid) in PROGRAMS {
            let code = compile(entry, target, solid).unwrap();
            out.extend((bytes(&code).len() as u32).to_le_bytes());
            out.extend(bytes(&code));
        }
        std::fs::write("model/shaders.bin", out).unwrap();
    }

    #[test]
    fn the_packed_shaders_are_up_to_date() {
        assert!(PACKED.starts_with(&mark_of_source().to_le_bytes()), "SHADERS has changed. Run: cargo test pack_shaders -- --ignored");
        assert!(PROGRAMS.iter().all(|p| program(p.0, p.1, p.2).is_ok_and(|c| c.starts_with(b"DXBC"))));
        assert!(program("nothing", "vs_5_0", false).is_err());
    }

    /// Shadows that are kept for a few pictures must not be seen. Compared with fresh ones, while she stands, looks
    /// around and begins to walk.
    #[test]
    fn old_shadows_look_like_new_ones() {
        let file = include_bytes!("../model/companion.vrm");
        let mut body = crate::body::Body::new(crate::vrm::load(file).unwrap()).unwrap();
        let (mut kept, mut fresh) = (Gpu::new(&body.model, file, 764.0).unwrap(), Gpu::new(&body.model, file, 764.0).unwrap());
        let (mut a, mut b) = (Pixmap::new(373, 764).unwrap(), Pixmap::new(373, 764).unwrap());
        let (mut worst, mut reused) = (0, 0);
        for i in 0..200 {
            let act = crate::body::Act { time: i as f32 * 0.033, look: ((i as f32 * 0.03).sin() * 0.3, 0.1), speed: if i > 150 { (i - 150) as f32 * 0.004 } else { 0.0 }, ..crate::body::tests::ACT };
            body.update(&act, 0.033);
            if i < 30 {
                continue;
            }
            let camera = crate::draw::camera(373.0, 764.0, body.place);
            let light = kept.sun;
            kept.draw(&body.model, camera, crate::draw::LIGHT, body.cheek(), &body.bones, &mut a, 764.0).unwrap();
            reused += (kept.sun == light && kept.posts_lit != kept.posts_drawn) as u32;
            fresh.lit_for = None;
            fresh.draw(&body.model, camera, crate::draw::LIGHT, body.cheek(), &body.bones, &mut b, 764.0).unwrap();
            let other = a.data().chunks_exact(4).zip(b.data().chunks_exact(4)).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 20)).count();
            worst = worst.max(other);
        }
        println!("shadows were kept for {reused} of 170 pictures, at most {worst} points differ by more than 20 of 255");
        assert!(reused > 40 && worst < 150, "{reused} {worst}");
    }

    #[test]
    fn works_one_picture_ahead() {
        let file = include_bytes!("../model/companion.vrm");
        let model = crate::vrm::load(file).unwrap();
        let mut gpu = Gpu::new(&model, file, 1528.0).unwrap();
        gpu.all_of_it = true; // the camera jumps here, and she would need another canvas
        let bones = vec![[Mat4::IDENTITY; MAX_BONES]; model.meshes.len()];
        let draw = |gpu: &mut Gpu, x: f32, height: u32| {
            let camera = Mat4::perspective_rh(0.45, 0.6, 0.1, 20.0) * Mat4::look_at_rh(Vec3::new(x, 0.85, -4.0), Vec3::new(x, 0.85, 0.0), Vec3::Y);
            let mut map = Pixmap::new(300, height).unwrap();
            let late = gpu.draw(&model, camera, Vec3::new(0.2, 0.4, -1.0), Vec4::ZERO, &bones, &mut map, 500.0).unwrap();
            (map.data().to_vec(), late)
        };
        let pictures = [0.0, 0.2, 0.4].map(|x| draw(&mut gpu, x, 500).0);
        gpu.ahead = true;
        assert_eq!(draw(&mut gpu, 0.0, 500), (pictures[2].clone(), true));
        assert_eq!(draw(&mut gpu, 0.2, 500), (pictures[0].clone(), true));
        assert!(!draw(&mut gpu, 0.2, 280).1, "another size has no picture from before");
        assert!(!draw(&mut gpu, 0.4, 500).1);
        assert_eq!(draw(&mut gpu, 0.0, 500), (pictures[2].clone(), true));
    }

    #[test]
    fn draws_a_t_pose_on_card_and_in_software() {
        let file = include_bytes!("../model/companion.vrm");
        let model = crate::vrm::load(file).unwrap();
        let camera = Mat4::perspective_rh(0.45, 0.6, 0.1, 20.0) * Mat4::look_at_rh(Vec3::new(0.0, 0.85, -4.0), Vec3::new(0.0, 0.85, 0.0), Vec3::Y);
        let bones = vec![[Mat4::IDENTITY; MAX_BONES]; model.meshes.len()];
        for (name, gpu) in [("card", Gpu::new(&model, file, 1000.0)), ("software", Gpu::with_driver(&model, file, 1000.0, D3D_DRIVER_TYPE_WARP))] {
            let mut gpu = gpu.unwrap();
            let mut map = Pixmap::new(600, 1000).unwrap();
            for _ in 0..3 {
                gpu.draw(&model, camera, Vec3::new(0.2, 0.4, -1.0), Vec4::ZERO, &bones, &mut map, 1000.0).unwrap();
            }
            println!("{name}: software renderer {}", gpu.is_software());
            assert_eq!(map.pixel(3, 3).unwrap().alpha(), 0);
            assert_eq!(map.pixel(300, 500).unwrap().alpha(), 255);
            map.save_png(format!("target/tpose-{name}.png")).unwrap();
        }
    }
}
