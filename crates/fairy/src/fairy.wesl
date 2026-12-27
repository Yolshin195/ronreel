// Одна краска на весь лес. Рисунок поверхности считается по формуле прямо
// здесь: ни одной картинки. Вид — целая часть альфы вершины (mesh.rs, Kind),
// дробная — затенение; uv — метры, v вдоль волокон; uv_b — ветер и номер детали.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{view, globals},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::apply_pbr_lighting,
    view_transformations::position_world_to_clip,
};
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;
import fairy::common::{Air, fog, sway, noise2, fbm2, hash1};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> air: Air;

@vertex
fn vertex(v0: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(v0, v0.instance_index);
    let m = mesh_functions::get_world_from_local(v0.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(m, vec4(v.position, 1.0));
    p = vec4(p.xyz + sway(p.xyz, v.uv_b.x, globals.time), 1.0);
    if v.color.a >= 13.0 && v.color.a < 14.0 {
        // пламя: языки пляшут тем сильнее, чем выше
        let k = v.uv.y;
        let a = globals.time * 6.0 + p.x * 9.0 - p.y * 5.0;
        p += vec4(sin(a) * 0.05, sin(a * 1.3) * 0.07, cos(a * 1.1) * 0.05, 0.0) * k * k;
    }
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v0.instance_index);
    // оттенок экземпляра едет в MeshTag
    let tag = mesh_functions::get_tag(v0.instance_index);
    var tint = vec3(1.0);
    if tag != 0u {
        tint = vec3(f32(tag & 255u), f32((tag >> 8u) & 255u), f32((tag >> 16u) & 255u)) / 128.0;
    }
    out.color = vec4(v.color.rgb * tint, v.color.a);
    out.uv = v.uv;
    out.uv_b = v.uv_b;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = v0.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(v0.instance_index, m[3]);
    return out;
}

// Расстояние до края и номер ближайшего камня в кладке.
fn stones(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    var best = 9.0;
    var second = 9.0;
    var id = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = vec2(f32(x), f32(y));
            let o = c + 0.5 + 0.36 * (vec2(hash1(i + c), hash1(i + c + 41.7)) * 2.0 - 1.0) - f;
            let d = max(abs(o.x), abs(o.y)) * 0.55 + length(o) * 0.45;
            if d < best {
                second = best;
                best = d;
                id = hash1(i + c + 7.3);
            } else if d < second {
                second = d;
            }
        }
    }
    return vec3(second - best, id, best);
}

fn hue(h: f32) -> vec3<f32> {
    // витраж: больше янтаря, местами вишня, синь, зелень, сирень
    if h < 0.60 { return vec3(1.0, 0.50, 0.11); }
    if h < 0.70 { return vec3(0.80, 0.10, 0.04); }
    if h < 0.81 { return vec3(0.05, 0.20, 0.50); }
    if h < 0.91 { return vec3(0.08, 0.36, 0.09); }
    return vec3(0.32, 0.09, 0.40);
}

fn bump(n: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>, hx: f32, hy: f32) -> vec3<f32> {
    let r1 = cross(dpy, n);
    let r2 = cross(n, dpx);
    let det = dot(dpx, r1);
    // на узких фасках соседние точки попадают на другую грань: крутизну держим
    var g = sign(det) * (hx * r1 + hy * r2) / max(abs(det), 1e-12);
    g *= min(1.0, 0.75 / max(length(g), 1e-6));
    return normalize(n - g);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    let kind = i32(floor(in.color.a + 0.002));
    let ao = clamp((in.color.a - f32(kind)) / 0.95, 0.0, 1.0);
    let p = in.world_position.xyz;
    let eye = view.world_position.xyz;
    let dist = length(p - eye);
    let uv = in.uv;
    let seed = in.uv_b.y;
    let up = normalize(in.world_normal).y;
    // мелочь видна вблизи, дальше остаётся ровный цвет: без ряби
    let near = 1.0 - smoothstep(9.0, 34.0, dist);
    let mid = 1.0 - smoothstep(35.0, 90.0, dist);

    var base = in.color.rgb;
    var h = 0.0;          // высота рельефа, м
    var rough = 0.88;
    var metal = 0.0;
    var through = 0.0;
    var own_normal = false;
    var glow = vec3(0.0);

    if kind == 0 {
        let w = sin(uv.x * 900.0) * sin(uv.y * 900.0);
        base *= 0.88 + 0.24 * fbm2(uv * 3.0) + w * 0.03 * near;
        h = fbm2(uv * 5.0) * 0.02;
        through = 0.25;
    } else if kind == 1 {
        // доска: волокна, сучки, тёмные щели по краям
        let warp = fbm2(vec2(uv.x * 3.0, uv.y * 0.7)) * 0.5;
        let grain = noise2(vec2((uv.x + warp * 0.12) * 85.0, uv.y * 3.5));
        let streak = noise2(vec2((uv.x + warp * 0.2) * 22.0, uv.y * 0.9 + seed * 9.0));
        base *= mix(1.0, 0.62 + 0.55 * streak + 0.28 * (grain - 0.5), 0.35 + 0.65 * mid);
        base = mix(base, base * vec3(0.72, 0.78, 0.70), smoothstep(0.55, 0.9, fbm2(uv * 1.3 + 31.0)) * 0.6);
        h = (grain * 0.0022 + streak * 0.004) * near;
        rough = 0.74;
    } else if kind == 2 {
        // кора: глубокие продольные борозды, мох снизу и сверху
        let warp = fbm2(uv * vec2(1.4, 0.6)) * 0.55;
        let r1 = 1.0 - abs(2.0 * noise2(vec2((uv.x + warp) * 4.2, uv.y * 0.55)) - 1.0);
        let r2 = 1.0 - abs(2.0 * noise2(vec2((uv.x + warp * 0.7) * 11.0, uv.y * 1.6 + 5.0)) - 1.0);
        let ridge = r1 * 0.65 + r2 * 0.35;
        base *= mix(0.95, 0.38 + 0.95 * ridge * ridge + 0.25 * noise2(uv * 23.0), mid);
        let m = fbm2(p.xz * 0.9 + p.y * 0.7) + up * 0.55 + clamp(1.0 - (p.y - air.a.x) / 3.2, 0.0, 1.0) * 0.36;
        let moss = smoothstep(0.62, 0.92, m);
        base = mix(base, vec3(0.105, 0.155, 0.028) * (0.6 + 0.9 * noise2(uv * 31.0)), moss * 0.85);
        h = ridge * 0.045 * mid + moss * noise2(uv * 40.0) * 0.008 * near;
        rough = 0.95;
    } else if kind == 3 {
        // лист: прожилка и разный тон у соседей
        base *= 0.78 + 0.5 * seed;
        base = mix(base, base * vec3(1.35, 1.12, 0.6), smoothstep(0.7, 1.0, hash1(vec2(seed * 91.0, 3.0))) * 0.5);
        let vein = 1.0 - smoothstep(0.02, 0.10, abs(uv.x - 0.5));
        base *= 1.0 + 0.18 * vein * near;
        through = 0.55;
        own_normal = true;
        rough = 0.7;
    } else if kind == 15 {
        // сердцевина кроны: листья чешуёй, между ними тень
        let a = stones(uv * 5.6 + seed * 7.0);
        let b = stones(uv * 9.0 + 3.1);
        let leaf = smoothstep(0.02, 0.30, a.x) * (0.55 + 0.75 * a.y) * mix(1.0, 0.55 + 0.7 * smoothstep(0.0, 0.25, b.x) * (0.6 + 0.6 * b.y), mid);
        base *= mix(1.0, 0.45 + 0.80 * leaf, 0.35 + 0.55 * mid);
        h = (smoothstep(0.0, 0.4, a.x) * 0.05 + a.y * 0.03) * mid;
        through = 0.35;
    } else if kind == 4 {
        base *= 0.85 + 0.3 * seed;
        through = 0.45;
        own_normal = true;
    } else if kind == 5 {
        // солома: тонкие стебли вниз по скату, ряды вязанок
        let strand = noise2(vec2(uv.x * 95.0 + fbm2(uv * 2.0) * 6.0, uv.y * 2.6));
        let clump = noise2(vec2(uv.x * 14.0, uv.y * 1.1 + 9.0));
        let row = fract(uv.y * 1.15 + 0.10 * noise2(vec2(uv.x * 3.0, 1.0)));
        base *= mix(1.0, 0.45 + 0.7 * strand + 0.35 * clump, 0.3 + 0.7 * mid);
        base *= 0.82 + 0.20 * smoothstep(0.0, 0.35, row);
        base = mix(base, base * vec3(0.70, 0.66, 0.62), smoothstep(0.45, 0.75, fbm2(uv * vec2(1.1, 0.5) + 5.0)) * 0.7);
        let moss = smoothstep(0.60, 0.80, fbm2(uv * 0.8 + 17.0) + 0.10 * strand);
        base = mix(base, vec3(0.13, 0.17, 0.035) * (0.6 + 0.8 * strand), moss * 0.75);
        h = (strand * 0.014 + clump * 0.03 + row * 0.02) * mid;
        rough = 0.95;
    } else if kind == 6 {
        // побелка: мазки, подтёки, пятна сырости снизу
        let a = fbm2(uv * 1.7);
        let b = fbm2(uv * vec2(6.0, 9.0) + 3.0);
        base *= 0.80 + 0.26 * a + 0.12 * b;
        base = mix(base, base * vec3(0.72, 0.68, 0.52), smoothstep(0.5, 0.8, fbm2(uv * vec2(2.6, 0.7) + 11.0)) * 0.55);
        h = (a * 0.012 + b * 0.007) * mid;
        rough = 0.95;
    } else if kind == 7 || kind == 14 {
        let a = fbm2(uv * 3.1);
        let b = noise2(uv * 21.0);
        base *= 0.72 + 0.4 * a + 0.16 * (b - 0.5) * near;
        h = (a * 0.03 + b * 0.004 * near) * mid;
        if kind == 14 {
            let c = stones(uv * vec2(3.2, 4.6));
            let joint = 1.0 - smoothstep(0.03, 0.13, c.x);
            base *= 0.72 + 0.55 * c.y;
            base = mix(base, base * vec3(0.42, 0.40, 0.36), joint * mid);
            h += (1.0 - joint) * 0.03 * mid;
        }
        let moss = smoothstep(0.66, 0.9, fbm2(p.xz * 1.6 + p.y * 1.9) + up * 0.20);
        base = mix(base, vec3(0.115, 0.165, 0.030) * (0.6 + 0.9 * b), moss * 0.85);
    } else if kind == 8 {
        // черепица из дранки: у каждой свой тон, местами мох
        let grain = noise2(vec2(uv.x * 60.0, uv.y * 5.0));
        base *= 0.70 + 0.36 * grain + 0.2 * noise2(uv * 7.0);
        let m = fbm2(p.xz * 0.75 + p.y * 0.4 + 3.0) + 0.16 * (hash1(vec2(seed * 77.0, 1.0)) - 0.5);
        let moss = smoothstep(0.52, 0.72, m) * smoothstep(0.1, 0.5, up);
        base = mix(base, vec3(0.15, 0.20, 0.035) * (0.55 + 0.9 * noise2(uv * 38.0)), moss * 0.85);
        h = (grain * 0.004 + moss * noise2(uv * 30.0) * 0.012) * near;
        rough = 0.85;
    } else if kind == 9 {
        // земля: цвет от вершин, край дороги рвёт шум, на дороге камешки и колеи
        let big = fbm2(p.xz * 0.33);
        let n = fbm2(p.xz * 2.3);
        let fine = noise2(p.xz * 17.0);
        let dirt = smoothstep(0.38, 0.62, in.uv_b.x + (n - 0.5) * 0.65 + (fine - 0.5) * 0.12);
        let grass = base * (0.62 + 0.55 * n + 0.30 * (fine - 0.5) * near) * mix(vec3(0.82, 0.95, 0.75), vec3(1.25, 1.12, 0.8), big);
        let c = stones(p.xz * 3.1 + n);
        let pebble = step(0.86, c.y) * (1.0 - smoothstep(0.05 + 0.15 * hash1(vec2(c.y * 91.0, 2.0)), 0.24, c.z)) * near * smoothstep(0.45, 0.65, big);
        var soil = mix(vec3(0.185, 0.105, 0.055), vec3(0.400, 0.255, 0.140), clamp(n * 1.3 - 0.15 + (big - 0.5) * 0.7, 0.0, 1.0));
        let rut = seed;
        soil *= 1.0 - 0.42 * rut * (0.6 + 0.8 * n);
        soil = mix(soil, vec3(0.24, 0.20, 0.16) * (0.5 + 0.7 * fine), pebble * 0.8);
        base = mix(grass, soil, dirt);
        h = mix(n * 0.05 + fine * 0.02 * near, n * 0.05 + fine * 0.008 * near + pebble * 0.02 - rut * 0.03, dirt) * mid;
        rough = mix(0.95, 0.90, dirt);
    } else if kind == 10 {
        let patina = smoothstep(0.55, 0.85, fbm2(uv * 2.4 + seed * 13.0));
        let brush = noise2(vec2(uv.x * 4.0, uv.y * 70.0));
        base *= 0.78 + 0.3 * brush + 0.2 * fbm2(uv * 7.0);
        base = mix(base, base * vec3(0.42, 0.50, 0.42), patina * 0.65);
        metal = 0.55 - 0.35 * patina;
        rough = 0.42 + 0.3 * patina;
        h = fbm2(uv * 9.0) * 0.004 * near;
    } else if kind == 11 {
        glow = base * air.a.w;
    } else if kind == 12 {
        // окно: свинцовые ромбы, за ними тёплая комната
        let q = vec2(uv.x + uv.y * 0.62, uv.y * 0.62 - uv.x) * 5.6;
        let e = abs(fract(q) - 0.5);
        let line = smoothstep(0.40, 0.45, max(e.x, e.y));
        let cell = floor(q);
        let r = hash1(cell + floor(seed * 9.0));
        var c = base * (0.55 + 0.75 * hash1(cell + 5.0));
        c = mix(c, hue(r) * (0.65 + 0.7 * hash1(cell + 5.0)), in.uv_b.x);
        // ярче у середины, как от лампы в глубине
        c *= 0.80 + 0.40 * fbm2(uv * 9.0);
        let lamp = 0.55 + 0.7 * exp(-dot(uv - vec2(0.0, 0.55), uv - vec2(0.0, 0.55)) * 2.6);
        glow = c * lamp * air.a.w * (1.0 - line * 0.93);
        base = vec3(0.03);
        rough = 0.25;
    } else {
        glow = base * 2.3 * (0.92 + 0.08 * sin(globals.time * 11.0 + p.x * 3.0));
    }

    // рельеф из высоты: один раз для всех видов
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    let hx = dpdx(h);
    let hy = dpdy(h);

    var pbr = pbr_input_from_standard_material(in, is_front);
    if own_normal {
        pbr.N = normalize(in.world_normal);
        pbr.world_normal = pbr.N;
    } else {
        pbr.N = bump(pbr.N, dpx, dpy, hx, hy);
    }
    pbr.material.base_color = vec4(base, 1.0);
    pbr.material.metallic = metal;
    pbr.material.perceptual_roughness = rough;
    pbr.material.reflectance = vec3(0.28 * near + 0.06);
    pbr.material.diffuse_transmission = through;
    // рассеянный свет неба долины здесь не нужен: в лесу свой, зелёный
    pbr.diffuse_occlusion = vec3(0.0);
    pbr.specular_occlusion = select(0.0, 0.8, kind == 10);
    var c = apply_pbr_lighting(pbr).rgb * (0.45 + 0.55 * ao);
    let hemi = mix(air.down.rgb, air.up.rgb, clamp(pbr.N.y * 0.5 + 0.5, 0.0, 1.0));
    let amb = mix(air.far.rgb, hemi, air.sun.w);
    c += base * amb * (0.20 + 0.80 * ao) * (1.0 - 0.4 * metal);
    if kind == 10 {
        // медь ловит небо и солнце: отражение по той же формуле, что дымка
        let r = reflect(-pbr.V, pbr.N);
        let sky = mix(air.down.rgb * 0.7, air.up.rgb * 1.5, smoothstep(-0.25, 0.7, r.y));
        let hot = pow(max(dot(r, normalize(air.sun.xyz)), 0.0), 14.0);
        c += base * (sky + air.fog2.rgb * hot * 1.6) * (0.25 + 0.75 * ao) * (0.9 - rough * 0.7) * 1.7 * mix(0.5, 1.0, air.sun.w);
    }
    c += glow;
    var f = fog(air, p, eye);
    if kind == 7 && dist > 60.0 {
        // старое колесо проступает сквозь дымку
        f.w *= 0.80;
    }
    var out: FragmentOutput;
    out.color = vec4(mix(c, f.rgb, f.w * select(1.0, 0.72, kind == 11 || kind == 12 || kind == 13)), 1.0);
    return out;
}
