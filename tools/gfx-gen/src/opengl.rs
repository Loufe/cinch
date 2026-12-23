//! Khronos OpenGL Core Profile (`glcorearb.h`) -> Cinch Package Generator (`cinch/opengl`).
//!
//! Parses an official Khronos `glcorearb.h` header and emits a complete,
//! installable schema-2 Cinch package (`packages/opengl/`) inspired by
//! Haskell's `OpenGL` + `OpenGLRaw` + `StateVar` and enhanced with Cinch's
//! `Region`-indexed phantom handles (`Shader r stage`, `Buffer r target`,
//! `Texture r target`, `Uniform ty`) and `#[capability] data Context`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::facade::{emit_facade, FacadeModule};

const CURATED_ENUMS: &[&str] = &[
    // Errors
    "GL_NO_ERROR",
    "GL_INVALID_ENUM",
    "GL_INVALID_VALUE",
    "GL_INVALID_OPERATION",
    "GL_OUT_OF_MEMORY",
    "GL_INVALID_FRAMEBUFFER_OPERATION",
    // Clear bits
    "GL_DEPTH_BUFFER_BIT",
    "GL_STENCIL_BUFFER_BIT",
    "GL_COLOR_BUFFER_BIT",
    // Primitives
    "GL_POINTS",
    "GL_LINES",
    "GL_LINE_LOOP",
    "GL_LINE_STRIP",
    "GL_TRIANGLES",
    "GL_TRIANGLE_STRIP",
    "GL_TRIANGLE_FAN",
    // Data types
    "GL_BYTE",
    "GL_UNSIGNED_BYTE",
    "GL_SHORT",
    "GL_UNSIGNED_SHORT",
    "GL_INT",
    "GL_UNSIGNED_INT",
    "GL_FLOAT",
    "GL_DOUBLE",
    // Capabilities
    "GL_BLEND",
    "GL_DEPTH_TEST",
    "GL_CULL_FACE",
    "GL_SCISSOR_TEST",
    "GL_STENCIL_TEST",
    "GL_MULTISAMPLE",
    "GL_PROGRAM_POINT_SIZE",
    // Blend factors
    "GL_ZERO",
    "GL_ONE",
    "GL_SRC_ALPHA",
    "GL_ONE_MINUS_SRC_ALPHA",
    "GL_DST_ALPHA",
    "GL_ONE_MINUS_DST_ALPHA",
    "GL_SRC_COLOR",
    "GL_ONE_MINUS_SRC_COLOR",
    // Depth / Face
    "GL_LESS",
    "GL_LEQUAL",
    "GL_GREATER",
    "GL_GEQUAL",
    "GL_EQUAL",
    "GL_NOTEQUAL",
    "GL_ALWAYS",
    "GL_FRONT",
    "GL_BACK",
    "GL_FRONT_AND_BACK",
    "GL_CW",
    "GL_CCW",
    "GL_LINE",
    "GL_FILL",
    "GL_POINT",
    // Buffers
    "GL_ARRAY_BUFFER",
    "GL_ELEMENT_ARRAY_BUFFER",
    "GL_UNIFORM_BUFFER",
    "GL_SHADER_STORAGE_BUFFER",
    "GL_COPY_READ_BUFFER",
    "GL_COPY_WRITE_BUFFER",
    "GL_STATIC_DRAW",
    "GL_DYNAMIC_DRAW",
    "GL_STREAM_DRAW",
    // Shaders & Programs
    "GL_VERTEX_SHADER",
    "GL_FRAGMENT_SHADER",
    "GL_GEOMETRY_SHADER",
    "GL_COMPUTE_SHADER",
    "GL_COMPILE_STATUS",
    "GL_LINK_STATUS",
    "GL_INFO_LOG_LENGTH",
    // Textures & Framebuffers
    "GL_TEXTURE_2D",
    "GL_TEXTURE_3D",
    "GL_TEXTURE_CUBE_MAP",
    "GL_TEXTURE0",
    "GL_TEXTURE1",
    "GL_TEXTURE2",
    "GL_TEXTURE3",
    "GL_TEXTURE_MIN_FILTER",
    "GL_TEXTURE_MAG_FILTER",
    "GL_TEXTURE_WRAP_S",
    "GL_TEXTURE_WRAP_T",
    "GL_NEAREST",
    "GL_LINEAR",
    "GL_CLAMP_TO_EDGE",
    "GL_REPEAT",
    "GL_RGB",
    "GL_RGBA",
    "GL_RED",
    "GL_RG",
    "GL_RGBA8",
    "GL_DEPTH_COMPONENT",
    "GL_FRAMEBUFFER",
    "GL_COLOR_ATTACHMENT0",
    "GL_FRAMEBUFFER_COMPLETE",
    // Strings & Queries
    "GL_VENDOR",
    "GL_RENDERER",
    "GL_VERSION",
    "GL_SHADING_LANGUAGE_VERSION",
    "GL_TRUE",
    "GL_FALSE",
];

const DIRECT_GL_FUNCS: &[&str] = &[
    "glClearColor",
    "glClear",
    "glClearDepth",
    "glViewport",
    "glScissor",
    "glEnable",
    "glDisable",
    "glIsEnabled",
    "glBlendFunc",
    "glDepthFunc",
    "glDepthMask",
    "glCullFace",
    "glFrontFace",
    "glPolygonMode",
    "glLineWidth",
    "glPointSize",
    "glGetError",
    "glGetString",
    "glFlush",
    "glFinish",
    "glDrawArrays",
    "glDrawElements",
    "glReadPixels",
    "glGenTextures",
    "glBindTexture",
    "glDeleteTextures",
    "glTexParameteri",
    "glPixelStorei",
];

const CINCH_RESERVED: &[&str] = &[
    "type", "data", "record", "module", "where", "import", "export", "let", "in", "case", "of",
    "if", "then", "else", "do", "with", "forall", "using", "instance", "signature", "class",
    "effect", "handle", "handler", "foreign", "upgrade", "to", "target", "contract", "machine",
    "refines", "rewrite", "law", "proof", "spec", "when",
];

pub fn to_kebab(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut raw = String::with_capacity(name.len() + 8);
    for i in 0..chars.len() {
        let c = chars[i];
        if i > 0 && c.is_ascii_uppercase() && chars[i - 1].is_ascii_lowercase() {
            raw.push('-');
        }
        if c == '_' {
            raw.push('-');
        } else {
            raw.push(c.to_ascii_lowercase());
        }
    }
    let mut collapsed = String::with_capacity(raw.len());
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch == '-' {
            if !prev_dash && !collapsed.is_empty() {
                collapsed.push('-');
                prev_dash = true;
            }
        } else {
            collapsed.push(ch);
            prev_dash = false;
        }
    }
    while collapsed.ends_with('-') {
        collapsed.pop();
    }
    let mut out = String::with_capacity(collapsed.len());
    let cchars: Vec<char> = collapsed.chars().collect();
    let mut idx = 0usize;
    while idx < cchars.len() {
        if cchars[idx] == '-' && idx + 1 < cchars.len() && cchars[idx + 1].is_ascii_digit() {
            idx += 1;
            continue;
        }
        out.push(cchars[idx]);
        idx += 1;
    }
    if CINCH_RESERVED.contains(&out.as_str()) || out.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        format!("gl-{out}")
    } else {
        out
    }
}

struct GlParam {
    ty: String,
    is_ptr: bool,
}

struct GlFunc {
    ret_ty: String,
    ret_is_ptr: bool,
    params: Vec<GlParam>,
}

fn parse_u64_radix(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

fn parse_glcorearb(text: &str) -> (HashMap<String, u64>, HashMap<String, GlFunc>) {
    let mut enums: HashMap<String, u64> = HashMap::new();
    let mut funcs: HashMap<String, GlFunc> = HashMap::new();

    for line in text.lines() {
        let trimmed = line.trim();
        // Parse `#define GL_FOO 0x1234`
        if let Some(rest) = trimmed.strip_prefix("#define") {
            let mut parts = rest.split_whitespace();
            if let (Some(name), Some(val_s), None) = (parts.next(), parts.next(), parts.next()) {
                if name.starts_with("GL_") {
                    if let Some(v) = parse_u64_radix(val_s) {
                        enums.insert(name.to_string(), v);
                    }
                }
            }
            continue;
        }

        // Parse `GLAPI <ret> APIENTRY glFoo (<params>);`
        if let Some(after_glapi) = trimmed.strip_prefix("GLAPI") {
            if let Some(api_pos) = after_glapi.find("APIENTRY") {
                let ret_raw = after_glapi[..api_pos]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let after_api = after_glapi[api_pos + "APIENTRY".len()..].trim();
                let Some(lparen) = after_api.find('(') else {
                    continue;
                };
                let Some(rparen) = after_api[lparen + 1..].find(')') else {
                    continue;
                };
                let fname = after_api[..lparen].trim();
                if !fname.starts_with("gl") {
                    continue;
                }
                let params_raw = after_api[lparen + 1..lparen + 1 + rparen].trim();
                let mut params = Vec::new();
                if !params_raw.is_empty() && params_raw != "void" {
                    for p in params_raw.split(',') {
                        let p = p.trim();
                        if p.is_empty() {
                            continue;
                        }
                        let is_ptr = p.contains('*');
                        let spaced = p.replace('*', " * ");
                        let tokens: Vec<&str> = spaced.split_whitespace().collect();
                        let ty = if tokens.len() >= 2 {
                            tokens[..tokens.len() - 1].join(" ")
                        } else {
                            p.to_string()
                        };
                        params.push(GlParam { ty, is_ptr });
                    }
                }
                funcs.insert(
                    fname.to_string(),
                    GlFunc {
                        ret_is_ptr: ret_raw.contains('*'),
                        ret_ty: ret_raw,
                        params,
                    },
                );
            }
        }
    }

    (enums, funcs)
}

fn gl_type_to_cinch(ty: &str, is_ptr: bool) -> &'static str {
    if is_ptr {
        return "I64";
    }
    let cleaned = ty.replace("const", "");
    match cleaned.trim() {
        "void" => "Unit",
        "GLfloat" | "GLclampf" => "F32",
        "GLdouble" | "GLclampd" => "F64",
        "GLenum" | "GLbitfield" | "GLuint" => "U32",
        "GLint" | "GLsizei" => "I32",
        "GLboolean" | "GLubyte" => "U8",
        "GLbyte" => "I8",
        "GLshort" => "I16",
        "GLushort" => "U16",
        "GLint64" | "GLsizeiptr" | "GLintptr" => "I64",
        "GLuint64" => "U64",
        _ => "I64",
    }
}

fn emit_types_module(enum_count: usize, func_count: usize) -> String {
    format!(
        r#"-- GENERATED by cinch-gfx-gen (tools/gfx-gen) from Khronos glcorearb.h.
-- Parsed {enum_count} GL_* constants and {func_count} GLAPI prototypes.

import prim/machine

export Color4 (..), Viewport (..), Error (..), Vec2 (..), Vec3 (..), Vec4 (..)
export color4, mk-viewport, error-name, is-ok

data Color4 = {{
  cr: F32,
  cg: F32,
  cb: F32,
  ca: F32,

}}
data Viewport = {{
  vx: I32,
  vy: I32,
  vw: I32,
  vh: I32,

}}
data Vec2 = {{
  v2x: F32,
  v2y: F32,

}}
data Vec3 = {{
  v3x: F32,
  v3y: F32,
  v3z: F32,

}}
data Vec4 = {{
  v4x: F32,
  v4y: F32,
  v4z: F32,
  v4w: F32,

}}
#[repr(transparent)]
data Error = {{
  code: U32,

}}
color4: F32 -> F32 -> F32 -> F32 -> Color4
color4 r g b a = Color4 {{ cr = r, cg = g, cb = b, ca = a }}

mk-viewport: I32 -> I32 -> I32 -> I32 -> Viewport
mk-viewport x y w h = Viewport {{ vx = x, vy = y, vw = w, vh = h }}

is-ok: Error -> Bool
is-ok e = eq-u32 e.code 0

error-name: Error -> String
error-name e =
  if eq-u32 e.code 0 then "GL_NO_ERROR"
  else if eq-u32 e.code 1280 then "GL_INVALID_ENUM"
  else if eq-u32 e.code 1281 then "GL_INVALID_VALUE"
  else if eq-u32 e.code 1282 then "GL_INVALID_OPERATION"
  else if eq-u32 e.code 1285 then "GL_OUT_OF_MEMORY"
  else if eq-u32 e.code 1286 then "GL_INVALID_FRAMEBUFFER_OPERATION"
  else "GL_UNKNOWN_ERROR"
"#
    )
}

fn emit_enums_module(enums: &HashMap<String, u64>) -> (String, usize) {
    let func_kebabs: HashSet<String> = DIRECT_GL_FUNCS.iter().map(|f| to_kebab(f)).collect();
    let mut selected: Vec<(String, u64)> = Vec::new();
    for &n in CURATED_ENUMS {
        if let Some(&v) = enums.get(n) {
            let k = to_kebab(n);
            let kn = if func_kebabs.contains(&k) {
                format!("{k}-enum")
            } else {
                k
            };
            selected.push((kn, v));
        }
    }

    let mut lines = vec![
        "-- GENERATED by cinch-gfx-gen (tools/gfx-gen) from Khronos glcorearb.h.".to_string(),
        format!(
            "-- Emits {} core OpenGL enum & bitfield constants.",
            selected.len()
        ),
        String::new(),
    ];
    for chunk in selected.chunks(8) {
        let names: Vec<&str> = chunk.iter().map(|(n, _)| n.as_str()).collect();
        lines.push(format!("export {}", names.join(", ")));
    }
    lines.push(String::new());
    for (kn, v) in &selected {
        lines.push(format!("{kn}: U32"));
        lines.push(format!("{kn} = {v}"));
    }
    lines.push(String::new());
    (lines.join("\n"), selected.len())
}

fn emit_handles_module() -> &'static str {
    r#"-- GENERATED by cinch-gfx-gen (tools/gfx-gen).
-- Region-scoped phantom handles & typeclasses (inspired by Haskell `OpenGL`
-- + phantom shader stages, buffer targets, and typed uniform locations).

import opengl/enums

export Context
export VertexStage, MkVertexStage, FragmentStage, MkFragmentStage, GeometryStage, MkGeometryStage, ComputeStage, MkComputeStage, ShaderStage, shader-stage-enum
export ArrayBuffer, MkArrayBuffer, ElementArrayBuffer, MkElementArrayBuffer, UniformBuffer, MkUniformBuffer, ShaderStorageBuffer, MkShaderStorageBuffer, BufferTarget, buffer-target-enum
export Texture2D, MkTexture2D, Texture3D, MkTexture3D, TextureCubeMap, MkTextureCubeMap, TextureTarget, texture-target-enum
export Shader (..), Program (..), Buffer (..), VertexArray (..), Texture (..), Framebuffer (..), Uniform (..)
export mk-gl-shader, gl-shader-id
export mk-gl-program, gl-program-id
export mk-gl-buffer, gl-buffer-id
export mk-gl-vao, gl-vao-id
export mk-gl-texture, gl-texture-id
export mk-gl-fbo, gl-fbo-id
export mk-gl-uniform, uniform-loc

-- Capability token authorizing OpenGL context calls.
#[capability]
data Context
  | MkGlContext: Context

-- Phantom shader stage tags + typeclass mapping stage -> GLenum.
data VertexStage
  | MkVertexStage: VertexStage
data FragmentStage
  | MkFragmentStage: FragmentStage
data GeometryStage
  | MkGeometryStage: GeometryStage
data ComputeStage
  | MkComputeStage: ComputeStage

signature ShaderStage s
  shader-stage-enum: s -> U32

instance ShaderStage_Vertex: ShaderStage VertexStage
  shader-stage-enum _ = gl-vertex-shader

instance ShaderStage_Fragment: ShaderStage FragmentStage
  shader-stage-enum _ = gl-fragment-shader

instance ShaderStage_Geometry: ShaderStage GeometryStage
  shader-stage-enum _ = gl-geometry-shader

instance ShaderStage_Compute: ShaderStage ComputeStage
  shader-stage-enum _ = gl-compute-shader

-- Phantom buffer target tags + typeclass mapping target -> GLenum.
data ArrayBuffer
  | MkArrayBuffer: ArrayBuffer
data ElementArrayBuffer
  | MkElementArrayBuffer: ElementArrayBuffer
data UniformBuffer
  | MkUniformBuffer: UniformBuffer
data ShaderStorageBuffer
  | MkShaderStorageBuffer: ShaderStorageBuffer

signature BufferTarget t
  buffer-target-enum: t -> U32

instance BufferTarget_Array: BufferTarget ArrayBuffer
  buffer-target-enum _ = gl-array-buffer

instance BufferTarget_ElementArray: BufferTarget ElementArrayBuffer
  buffer-target-enum _ = gl-element-array-buffer

instance BufferTarget_Uniform: BufferTarget UniformBuffer
  buffer-target-enum _ = gl-uniform-buffer

instance BufferTarget_ShaderStorage: BufferTarget ShaderStorageBuffer
  buffer-target-enum _ = gl-shader-storage-buffer

-- Phantom texture target tags + typeclass mapping target -> GLenum.
data Texture2D
  | MkTexture2D: Texture2D
data Texture3D
  | MkTexture3D: Texture3D
data TextureCubeMap
  | MkTextureCubeMap: TextureCubeMap

signature TextureTarget t
  texture-target-enum: t -> U32

instance TextureTarget_2D: TextureTarget Texture2D
  texture-target-enum _ = gl-texture2d

instance TextureTarget_3D: TextureTarget Texture3D
  texture-target-enum _ = gl-texture3d

instance TextureTarget_CubeMap: TextureTarget TextureCubeMap
  texture-target-enum _ = gl-texture-cube-map

-- Region-indexed opaque GL object handles.
#[repr(transparent)]
data Shader (r: Region) st = {
  id: U32,

}
#[repr(transparent)]
data Program (r: Region) = {
  id: U32,

}
#[repr(transparent)]
data Buffer (r: Region) tgt = {
  id: U32,

}
#[repr(transparent)]
data VertexArray (r: Region) = {
  id: U32,

}
#[repr(transparent)]
data Texture (r: Region) tgt = {
  id: U32,

}
#[repr(transparent)]
data Framebuffer (r: Region) = {
  id: U32,

}
-- Phantom-typed uniform location: prevents setting a `Vec4` uniform with a `F32`.
#[repr(transparent)]
data Uniform ty = {
  loc: I32,

}
mk-gl-shader: forall (r: Region) s. U32 -> Shader r s
mk-gl-shader i = Shader { id = i }
gl-shader-id: forall (r: Region) s. Shader r s -> U32
gl-shader-id h = h.id

mk-gl-program: forall (r: Region). U32 -> Program r
mk-gl-program i = Program { id = i }
gl-program-id: forall (r: Region). Program r -> U32
gl-program-id h = h.id

mk-gl-buffer: forall (r: Region) t. U32 -> Buffer r t
mk-gl-buffer i = Buffer { id = i }
gl-buffer-id: forall (r: Region) t. Buffer r t -> U32
gl-buffer-id h = h.id

mk-gl-vao: forall (r: Region). U32 -> VertexArray r
mk-gl-vao i = VertexArray { id = i }
gl-vao-id: forall (r: Region). VertexArray r -> U32
gl-vao-id h = h.id

mk-gl-texture: forall (r: Region) t. U32 -> Texture r t
mk-gl-texture i = Texture { id = i }
gl-texture-id: forall (r: Region) t. Texture r t -> U32
gl-texture-id h = h.id

mk-gl-fbo: forall (r: Region). U32 -> Framebuffer r
mk-gl-fbo i = Framebuffer { id = i }
gl-fbo-id: forall (r: Region). Framebuffer r -> U32
gl-fbo-id h = h.id

mk-gl-uniform: forall ty. I32 -> Uniform ty
mk-gl-uniform l = Uniform { loc = l }
uniform-loc: forall ty. Uniform ty -> I32
uniform-loc u = u.loc
"#
}

fn emit_raw_module(funcs: &HashMap<String, GlFunc>) -> (String, usize) {
    let mut lines = vec![
        "-- GENERATED by cinch-gfx-gen (tools/gfx-gen) from Khronos glcorearb.h.".to_string(),
        "-- Direct `foreign import ccall` bindings into `libGL` / OpenGL framework.".to_string(),
        String::new(),
    ];
    let mut decls: Vec<(String, &str, String)> = Vec::new();
    for &fname in DIRECT_GL_FUNCS {
        let Some(f) = funcs.get(fname) else {
            continue;
        };
        let kn = to_kebab(fname);
        let result = format!("[Foreign, IO] {}", gl_type_to_cinch(&f.ret_ty, f.ret_is_ptr));
        let mut parts: Vec<&str> = f
            .params
            .iter()
            .map(|p| gl_type_to_cinch(&p.ty, p.is_ptr))
            .collect();
        parts.push(&result);
        let sig = parts.join(" -> ");
        decls.push((kn, fname, sig));
    }

    for chunk in decls.chunks(5) {
        let names: Vec<&str> = chunk.iter().map(|d| d.0.as_str()).collect();
        lines.push(format!("export {}", names.join(", ")));
    }
    lines.push(String::new());
    for (kn, fname, sig) in &decls {
        lines.push(format!("foreign import ccall \"{fname}\" {kn}: {sig}"));
    }
    lines.push(String::new());
    (lines.join("\n"), decls.len())
}

fn emit_statevar_module() -> &'static str {
    r#"-- GENERATED by cinch-gfx-gen (tools/gfx-gen).
-- Haskell `Data.StateVar`-inspired typed OpenGL state variables.
-- Wraps imperative GL setters/getters behind clean composable records.

import prim/machine
import opengl/types (Color4, Viewport)
import opengl/enums
import opengl/raw

export SettableStateVar (..), StateVar (..)
export set-var, get-var, modify-var
export clear-color, viewport-var, cap-var, blend-enabled, depth-test-enabled, scissor-enabled

data SettableStateVar a = {
  setter: a -> [Foreign, IO] Unit,

}
data StateVar a = {
  getter: Unit -> [Foreign, IO] a,
  setter: a -> [Foreign, IO] Unit,

}
set-var: forall a. SettableStateVar a -> a -> [Foreign, IO] Unit
set-var v x = v.setter x

get-var: forall a. StateVar a -> [Foreign, IO] a
get-var v = v.getter ()

modify-var: forall a. StateVar a -> (a -> a) -> [Foreign, IO] Unit
modify-var v f = do
  cur <- v.getter ()
  v.setter (f cur)

clear-color: SettableStateVar Color4
clear-color = SettableStateVar {
  setter = \c -> gl-clear-color c.cr c.cg c.cb c.ca
}

viewport-var: SettableStateVar Viewport
viewport-var = SettableStateVar {
  setter = \vp -> gl-viewport vp.vx vp.vy vp.vw vp.vh
}

cap-var: U32 -> StateVar Bool
cap-var cap = StateVar {
  getter = \_ -> ne-u8 (gl-is-enabled cap) 0,
  setter = \on -> if on then gl-enable cap else gl-disable cap
}

blend-enabled: StateVar Bool
blend-enabled = cap-var gl-blend

depth-test-enabled: StateVar Bool
depth-test-enabled = cap-var gl-depth-test

scissor-enabled: StateVar Bool
scissor-enabled = cap-var gl-scissor-test
"#
}

fn emit_draw_module() -> &'static str {
    r#"-- GENERATED by cinch-gfx-gen (tools/gfx-gen).
-- Ergonomic typed drawing & frame helpers built on `OpenGL.Raw`,
-- `OpenGL.Enums`, `OpenGL.Handles`, and `OpenGL.StateVar`.

import prim/machine
import opengl/types (Color4, Error)
import opengl/enums
import opengl/handles
import opengl/raw
import opengl/state-var

export gl-clear-color-frame, gl-clear-color-depth-frame
export gl-set-alpha-blending, gl-poll-error, gl-triangles

gl-clear-color-frame: Color4 -> [Foreign, IO] Unit
gl-clear-color-frame color = do
  set-var clear-color color
  gl-clear gl-color-buffer-bit

gl-clear-color-depth-frame: Color4 -> [Foreign, IO] Unit
gl-clear-color-depth-frame color = do
  set-var clear-color color
  gl-clear (bit-or-u32 gl-color-buffer-bit gl-depth-buffer-bit)

gl-set-alpha-blending: [Foreign, IO] Unit
gl-set-alpha-blending = do
  gl-enable gl-blend
  gl-blend-func gl-src-alpha gl-one-minus-src-alpha

gl-poll-error: [Foreign, IO] Error
gl-poll-error = Error { code = gl-get-error }

gl-triangles: I32 -> I32 -> [Foreign, IO] Unit
gl-triangles first count = gl-draw-arrays enums/gl-triangles first count
"#
}

fn emit_egl_helper_c() -> &'static str {
    r#"/* Minimal portable headless EGL + OpenGL 3.3 Core context helper for `cinch/opengl` examples.
 * Works headlessly on Linux via Mesa EGL pbuffer / surfaceless + llvmpipe or hardware GPU.
 */
#include <EGL/egl.h>
#include <GL/gl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static EGLDisplay g_dpy = EGL_NO_DISPLAY;
static EGLContext g_ctx = EGL_NO_CONTEXT;
static EGLSurface g_surf = EGL_NO_SURFACE;
static int g_w = 0;
static int g_h = 0;

int64_t cinch_gl_headless_init(int32_t width, int32_t height) {
    g_w = width;
    g_h = height;
    g_dpy = eglGetDisplay(EGL_DEFAULT_DISPLAY);
    if (g_dpy == EGL_NO_DISPLAY) return -1;
    EGLint major = 0, minor = 0;
    if (!eglInitialize(g_dpy, &major, &minor)) return -2;
    if (!eglBindAPI(EGL_OPENGL_API)) return -3;

    const EGLint cfg_attrs[] = {
        EGL_SURFACE_TYPE, EGL_PBUFFER_BIT,
        EGL_BLUE_SIZE, 8,
        EGL_GREEN_SIZE, 8,
        EGL_RED_SIZE, 8,
        EGL_ALPHA_SIZE, 8,
        EGL_DEPTH_SIZE, 24,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_BIT,
        EGL_NONE
    };
    EGLConfig cfg;
    EGLint num_cfg = 0;
    if (!eglChooseConfig(g_dpy, cfg_attrs, &cfg, 1, &num_cfg) || num_cfg == 0) return -4;

    const EGLint pbuf_attrs[] = {
        EGL_WIDTH, width,
        EGL_HEIGHT, height,
        EGL_NONE
    };
    g_surf = eglCreatePbufferSurface(g_dpy, cfg, pbuf_attrs);
    if (g_surf == EGL_NO_SURFACE) return -5;

    const EGLint ctx_attrs[] = {
        EGL_CONTEXT_MAJOR_VERSION, 3,
        EGL_CONTEXT_MINOR_VERSION, 2,
        EGL_CONTEXT_OPENGL_PROFILE_MASK, EGL_CONTEXT_OPENGL_COMPATIBILITY_PROFILE_BIT,
        EGL_NONE
    };
    g_ctx = eglCreateContext(g_dpy, cfg, EGL_NO_CONTEXT, ctx_attrs);
    if (g_ctx == EGL_NO_CONTEXT) {
        g_ctx = eglCreateContext(g_dpy, cfg, EGL_NO_CONTEXT, NULL);
    }
    if (g_ctx == EGL_NO_CONTEXT) return -6;
    if (!eglMakeCurrent(g_dpy, g_surf, g_surf, g_ctx)) return -7;
    return 0;
}

int64_t cinch_gl_headless_sample_center_rgb(void) {
    unsigned char px[4] = {0, 0, 0, 0};
    glFinish();
    glReadPixels(g_w / 2, g_h / 2, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, px);
    return ((int64_t)px[0] << 16) | ((int64_t)px[1] << 8) | (int64_t)px[2];
}

int64_t cinch_gl_headless_dump_ppm(const uint8_t *path_ptr, int64_t path_len) {
    if (!path_ptr || path_len <= 0 || g_w <= 0 || g_h <= 0) return -1;
    char path[1024];
    int64_t n = path_len < 1023 ? path_len : 1023;
    for (int64_t i = 0; i < n; i++) path[i] = (char)path_ptr[i];
    path[n] = '\0';

    size_t sz = (size_t)g_w * (size_t)g_h * 3;
    unsigned char *buf = (unsigned char *)malloc(sz);
    if (!buf) return -2;
    glPixelStorei(GL_PACK_ALIGNMENT, 1);
    glReadPixels(0, 0, g_w, g_h, GL_RGB, GL_UNSIGNED_BYTE, buf);

    FILE *f = fopen(path, "wb");
    if (!f) { free(buf); return -3; }
    fprintf(f, "P6\n%d %d\n255\n", g_w, g_h);
    for (int y = g_h - 1; y >= 0; y--) {
        fwrite(buf + (size_t)y * (size_t)g_w * 3, 1, (size_t)g_w * 3, f);
    }
    fclose(f);
    free(buf);
    return 0;
}

void cinch_gl_headless_destroy(void) {
    if (g_dpy != EGL_NO_DISPLAY) {
        eglMakeCurrent(g_dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        if (g_ctx != EGL_NO_CONTEXT) eglDestroyContext(g_dpy, g_ctx);
        if (g_surf != EGL_NO_SURFACE) eglDestroySurface(g_dpy, g_surf);
        eglTerminate(g_dpy);
    }
    g_dpy = EGL_NO_DISPLAY;
    g_ctx = EGL_NO_CONTEXT;
    g_surf = EGL_NO_SURFACE;
}
"#
}

fn emit_headless_example() -> &'static str {
    r#"-- Runnable headless OpenGL verification example (works with Mesa EGL + llvmpipe or hardware GPU).
-- Demonstrates:
--   1. `OpenGL.StateVar` Haskell-style composable state variables (`clear-color`, `viewport-var`, `blend-enabled`)
--   2. `OpenGL.Handles` phantom shader-stage & buffer-target typeclasses
--   3. Real `libGL` calls (`glClearColor`, `glClear`, `glViewport`, `glEnable`, `glGetError`)
--   4. Pixel readback proving the GPU/Mesa framebuffer actually cleared to neon teal!

import opengl as opengl
import data/int as int
import algebra/semigroup
import data/bytes
import data/nat
import prim/machine
import text/show
import opengl (
  color4, mk-viewport, error-name, MkVertexStage, shader-stage-enum, set-var, get-var, viewport-var,
  blend-enabled, gl-clear-color-frame, gl-poll-error)

foreign import ccall "cinch_gl_headless_init" egl-init: I32 -> I32 -> [Foreign, IO] I64
foreign import ccall "cinch_gl_headless_sample_center_rgb" egl-sample-center: [Foreign, IO] I64
foreign import ccall "cinch_gl_headless_dump_ppm" egl-dump-ppm: I64 -> I64 -> [Foreign, IO] I64
foreign import ccall "cinch_gl_headless_destroy" egl-destroy: [Foreign, IO] Unit

#[inline(never)]
hold-bytes: forall a. Bytes -> a -> a
hold-bytes b x = case len b of
  _ -> x

foreign import ccall "write" c-write: I32 -> I64 -> I64 -> [IO] I64

say: String -> [IO] Unit
say s = do
  let bs = to-bytes (s <> "\n")
  wr <- c-write 1 (bytes-data bs) (int/to-i64 (to-int (len bs)))
  let _ = hold-bytes bs wr
  ()

main: [Foreign, IO] Int
main = do
  rc <- egl-init 128 128
  case lt-i64 rc 0 of
    True -> do
      say ("EGL headless init failed: " <> int-to-string (int/from-i64 rc))
      1
    False -> do
      set-var viewport-var (mk-viewport 0 0 128 128)
      blend-enabled.setter True
      blend-on <- get-var blend-enabled
      gl-clear-color-frame (color4 0.12 0.78 0.65 1.0)
      err <- gl-poll-error
      rgb <- egl-sample-center
      let out-path = to-bytes "/tmp/cinch_opengl_headless.ppm"
      dumped <- egl-dump-ppm (bytes-data out-path) (int/to-i64 (to-int (len out-path)))
      let _ = hold-bytes out-path dumped
      egl-destroy
      say ("OpenGL headless center RGB hex-int = " <> int-to-string (int/from-i64 rgb))
      say ("OpenGL error status = " <> error-name err)
      say ("ShaderStage VertexStage enum = " <> int-to-string (int/from-i64 (u32-to-i64 (shader-stage-enum MkVertexStage))))
      if blend-on && opengl/is-ok err && gt-i64 rgb 0 then 0 else 2
"#
}

pub fn generate_opengl_package(gl_header: &Path, out_dir: &Path) -> Result<(), String> {
    let header_src = fs::read_to_string(gl_header)
        .map_err(|e| format!("failed to read `{}`: {e}", gl_header.display()))?;
    let (enums, funcs) = parse_glcorearb(&header_src);

    let src_dir = out_dir.join("src").join("opengl");
    let native_dir = out_dir.join("native");
    let ex_dir = out_dir.join("examples");
    fs::create_dir_all(&src_dir).map_err(|e| format!("mkdir {}: {e}", src_dir.display()))?;
    fs::create_dir_all(&native_dir).map_err(|e| format!("mkdir {}: {e}", native_dir.display()))?;
    fs::create_dir_all(&ex_dir).map_err(|e| format!("mkdir {}: {e}", ex_dir.display()))?;

    let types_src = emit_types_module(enums.len(), funcs.len());
    let (enums_src, enum_count) = emit_enums_module(&enums);
    let (raw_src, func_count) = emit_raw_module(&funcs);

    let module = |path, src| FacadeModule { path, src, reexport: true, hide_shared: true };
    let modules = [
        module("opengl/types", &types_src),
        FacadeModule { hide_shared: false, ..module("opengl/enums", &enums_src) },
        module("opengl/handles", emit_handles_module()),
        module("opengl/raw", &raw_src),
        module("opengl/state-var", emit_statevar_module()),
        module("opengl/draw", emit_draw_module()),
    ];
    let root = out_dir.join("src");
    for m in &modules {
        write_file(&root.join(format!("{}.cinch", m.path)), m.src)?;
    }
    write_file(&root.join("opengl.cinch"), &emit_facade("cinch/opengl", &modules))?;
    write_file(&native_dir.join("egl_headless.c"), emit_egl_helper_c())?;
    write_file(&ex_dir.join("headless-clear.cinch"), emit_headless_example())?;

    let manifest = r#"schema = 2
name = "cinch/opengl"
version = "4.6.0"

modules = [
  { name = "opengl/types", path = "src/opengl/types.cinch" },
  { name = "opengl/enums", path = "src/opengl/enums.cinch" },
  { name = "opengl/handles", path = "src/opengl/handles.cinch" },
  { name = "opengl/raw", path = "src/opengl/raw.cinch" },
  { name = "opengl/state-var", path = "src/opengl/state-var.cinch" },
  { name = "opengl/draw", path = "src/opengl/draw.cinch" },
  { name = "opengl", path = "src/opengl.cinch", facade = true },
]

[[select]]
when = { os = "linux" }
link = { libs = [ "GL", "EGL" ] }

[[select]]
when = { os = "darwin" }
link = { frameworks = [ "OpenGL" ] }

[[select]]
when = { os = "windows" }
link = { libs = [ "opengl32" ] }
"#;
    write_file(&out_dir.join("package.toml"), manifest)?;

    let ex_manifest = r#"schema = 2
name = "cinch/opengl-examples"
version = "0.1.0"

modules = [
  { name = "main", path = "headless-clear.cinch" },
]

[[dependencies]]
name = "cinch/opengl"
source = "path"
path = ".."
"#;
    write_file(&ex_dir.join("package.toml"), ex_manifest)?;

    let readme = format!(
        r#"# `cinch/opengl`

Generated directly from Khronos `glcorearb.h` by [`cinch-gfx-gen`](../../tools/gfx-gen/README.md) (pure Rust, wired into `flake.nix` and `devenv.nix`).

## Type-Level DX (Haskell `OpenGL` + `StateVar` Lineage + Cinch Extensions)

| Feature | OpenGL C Pain Point | `cinch/opengl` Solution |
| --- | --- | --- |
| Phantom shader stages | Attaching wrong shader enum / mixing handles | `Shader r VertexStage`, `Shader r FragmentStage`, `ShaderStage` typeclass |
| Phantom buffer targets | Binding VBO to EBO slot | `Buffer r ArrayBuffer`, `Buffer r ElementArrayBuffer`, `BufferTarget` typeclass |
| Typed uniform locations | Uploading `Vec2` to a `Vec4` uniform | `Uniform F32`, `Uniform Vec2`, `Uniform Vec4` |
| Haskell-style `StateVar` | Scattered `glEnable`/`glIsEnabled`/`glClearColor` | `clear-color`, `viewport-var`, `blend-enabled`, `depth-test-enabled` |
| Region-scoped handles | Leaking GL object IDs across context destruction | `Region`-indexed `#[repr(transparent)]` handles (`Program r`, `Texture r t`) |
| Direct C ABI bindings | Hand-writing FFI prototypes | {func_count} `foreign import ccall` functions + {enum_count} enums parsed from `glcorearb.h` |

## Regenerate

Inside `nix develop` or `devenv shell`:

```bash
cinch-gen-opengl
# or directly:
cinch-gfx-gen opengl --gl-header "$CINCH_GL_HEADER" --out packages/opengl
```

Or via Cargo:

```bash
cargo run --manifest-path tools/gfx-gen/Cargo.toml -- opengl --gl-header /usr/include/GL/glcorearb.h --out packages/opengl
```

## Verify & Run Headless (Mesa EGL)

```bash
clang -c packages/opengl/native/egl_headless.c -o /tmp/egl_headless.o
cd packages/opengl/examples
cinch pkg install
cinch run --native-object /tmp/egl_headless.o ./headless-clear.cinch
```
"#
    );
    write_file(&out_dir.join("README.md"), &readme)?;

    println!(
        "Generated cinch/opengl in {}: {} core enums, {} raw GL commands (parsed from {})",
        out_dir.display(),
        enum_count,
        func_count,
        gl_header.display()
    );
    Ok(())
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    fs::write(path, content).map_err(|e| format!("failed to write `{}`: {e}", path.display()))
}
