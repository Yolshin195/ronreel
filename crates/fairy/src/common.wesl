// Дымка, шум и ветер леса. Их берут и поверхности, и воздух.

struct Air {
    sun: vec4<f32>,
    fog0: vec4<f32>,
    fog1: vec4<f32>,
    fog2: vec4<f32>,
    up: vec4<f32>,
    down: vec4<f32>,
    far: vec4<f32>,
    a: vec4<f32>,
}

fn hash1(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash1(i), hash1(i + vec2(1.0, 0.0)), u.x), mix(hash1(i + vec2(0.0, 1.0)), hash1(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn fbm2(p: vec2<f32>) -> f32 {
    return noise2(p) * 0.55 + noise2(p * 2.07 + 13.1) * 0.29 + noise2(p * 4.3 + 7.7) * 0.16;
}

// Цвет дымки в этой стороне: тёмная зелень в тени, золото к солнцу.
fn fog_color(s: Air, d: vec3<f32>) -> vec3<f32> {
    let flat_d = normalize(vec3(d.x, d.y * 0.35, d.z) + 1e-5);
    let flat_s = normalize(vec3(s.sun.x, s.sun.y * 0.5, s.sun.z));
    let q = max(dot(flat_d, flat_s), 0.0);
    var c = mix(s.fog0.rgb, s.fog1.rgb, smoothstep(0.15, 0.95, q));
    c = mix(c, s.fog2.rgb, pow(q, 9.0) * 0.85);
    // выше, к кронам, светлее
    return c * (0.85 + 0.35 * clamp(d.y * 2.0, 0.0, 1.0));
}

// xyz — цвет, w — сколько дымки на луче.
fn fog(s: Air, p: vec3<f32>, eye: vec3<f32>) -> vec4<f32> {
    let v = p - eye;
    let dist = length(v);
    let low = exp(-max(p.y - s.a.x, 0.0) / 7.0);
    let dens = 0.55 + s.a.y * low;
    let f = (1.0 - exp(-max(dist - s.a.z, 0.0) / s.fog0.a * dens)) * 0.96;
    return vec4(fog_color(s, v / max(dist, 1e-3)), f * s.sun.w);
}

// Листва и трава на ветру; w — насколько деталь гибкая.
fn sway(p: vec3<f32>, w: f32, t: f32) -> vec3<f32> {
    if w < 0.001 {
        return vec3(0.0);
    }
    let gust = 0.55 + 0.45 * sin(t * 0.6 + p.x * 0.21 + p.z * 0.13);
    let a = t * 1.7 + p.x * 0.9 + p.z * 0.7;
    return vec3(sin(a) * 0.055, cos(a * 1.3 + p.y) * 0.02, sin(a * 0.83 + 1.7) * 0.04) * w * gust;
}
