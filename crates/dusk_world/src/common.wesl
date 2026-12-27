// Общие формулы неба и дымки: их берут земля и предметы, небо, вода, дым.

struct Dusk {
    // rgb — цвет, a — высота (0 горизонт … 1 зенит)
    sky: array<vec4<f32>, 8>,
    halo0: vec4<f32>,
    halo1: vec4<f32>,
    // направление на солнце, радиус диска в радианах
    sun: vec4<f32>,
    haze0: vec4<f32>,
    haze1: vec4<f32>,
    haze2: vec4<f32>,
    // дальность дымки, туман у земли, высота земли
    a: vec4<f32>,
    // яркость окон, огня, солнца, звёзд
    b: vec4<f32>,
}

fn sky_color(s: Dusk, d: vec3<f32>) -> vec3<f32> {
    let h = max(d.y, 0.0);
    var stops = s.sky;
    var c = stops[0].rgb;
    for (var i = 1u; i < 8u; i++) {
        let k = clamp((h - stops[i - 1u].a) / max(stops[i].a - stops[i - 1u].a, 1e-5), 0.0, 1.0);
        c = mix(c, stops[i].rgb, k);
    }
    let q = max(dot(d, s.sun.xyz), 0.0);
    c = mix(c, s.halo0.rgb, pow(q, 14.0) * 0.55);
    return mix(c, s.halo1.rgb, pow(q, 140.0) * 0.85);
}

// Дымка: xyz — цвет, w — сколько её на этом луче. p — точка, eye — камера.
fn haze(s: Dusk, p: vec3<f32>, eye: vec3<f32>, k: f32) -> vec4<f32> {
    let v = p - eye;
    let dist = length(v);
    let low = min(exp(-(p.y - s.a.z) / 38.0), 1.15);
    let dens = 0.55 + low * s.a.y;
    let f = (1.0 - exp(-max(dist - 60.0 * (1.0 - s.haze0.a), 0.0) / s.a.x * dens)) * 0.97 * k;
    let q = max(dot(v / max(dist, 1e-3), s.sun.xyz), 0.0);
    var c = mix(s.haze0.rgb, s.haze1.rgb, pow(q, 9.0));
    c = mix(c, s.haze2.rgb, pow(q, 70.0) * 0.75);
    return vec4(c * 0.92, f);
}

fn hash3(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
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

// Вид поверхности из альфы цвета вершины (tools/world/kit.py, KIND).
fn kind_of(alpha: f32) -> f32 {
    return (1.0 - alpha) * 16.0;
}

// Ветер и огонь: сдвиг вершины в мире. Листва и ткань качаются кончиками,
// языки пламени пляшут тем сильнее, чем выше.
fn sway(p: vec3<f32>, kind: f32, t: f32) -> vec3<f32> {
    if kind > 8.5 {
        let k = clamp(kind - 9.0, 0.0, 1.0);
        let a = t * 6.0 + p.x * 9.0 - p.y * 5.0;
        return vec3(sin(a) * 0.05 + sin(a * 1.9 + 1.3) * 0.03, sin(a * 1.3 + p.z * 7.0) * 0.07, cos(a * 1.1 + p.z * 8.0) * 0.045) * k * k;
    }
    if kind > 5.5 {
        let k = clamp(kind - 6.0, 0.0, 1.0);
        let gust = 0.6 + 0.4 * sin(t * 0.7 + p.x * 0.35 + p.z * 0.2);
        let a = t * 2.1 + p.x * 1.7 + p.z * 1.3;
        return vec3(sin(a) * 0.045, cos(a * 0.8) * 0.008, sin(a * 0.9 + 1.0) * 0.03) * k * gust;
    }
    return vec3(0.0);
}
