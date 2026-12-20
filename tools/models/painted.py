"""«Нарисованные» текстуры для моделей ronreel (стиль в духе Albion Online:
насыщенные цвета, мазки, светлый верх, тёплый свет и прохладные тени).

Как это работает:
1. Детали собираются как обычно (lowpoly.py). Каждой детали задаётся вид
   поверхности (kind: wood, paint, foliage, stone…) и основной цвет —
   `tag(obj, kind, color)`. Цвет кладётся в атрибут вершин `base`.
2. `bake_group(objs, name)` склеивает детали одного вида в один меш,
   разворачивает UV и запекает в Cycles четыре служебные карты: основной
   цвет, положение и нормаль каждой точки, затенение (AO).
3. По этим картам numpy «рисует» текстуру: крупные пятна цвета, мазки,
   светлый верх, грязь у земли, тени с холодным оттенком. Получается одна
   текстура на меш, свет из Blender (AO) уже в ней.
4. glow (свечение) и glass (стекло) не запекаются — это простые материалы.

Модель с такими текстурами выгружается в .glb с текстурами в JPEG.
"""

import math
import os
import tempfile

import bpy
import numpy as np

import lowpoly as lp

TMP = tempfile.mkdtemp(prefix="painted_")

# Свойства поверхностей: шероховатость и параметры «кисти».
KINDS = {
    "plain": dict(rough=0.8, var=0.12, strokes=0.1),
    "paint": dict(rough=0.55, var=0.06, strokes=0.035, top=0.12, grime=0.25, grime_h=0.9),
    "metal": dict(rough=0.4, var=0.08, strokes=0.05, top=0.3),
    "wood": dict(rough=0.85, var=0.2, strokes=0.5, stroke_axis="x", stroke_scale=9.0, top=0.2),
    "wood_v": dict(rough=0.85, var=0.2, strokes=0.5, stroke_axis="z", stroke_scale=9.0, top=0.15),
    "bark": dict(rough=0.95, var=0.2, strokes=0.55, stroke_axis="z", stroke_scale=14.0, top=0.1, hue=0.05),
    "foliage": dict(rough=0.9, var=0.25, hue=0.14, strokes=0.2, stroke_scale=6.0, top=0.75, bottom=0.55,
                    speck=0.35, speck_scale=9.0),
    "stone": dict(rough=0.9, var=0.25, strokes=0.25, stroke_scale=5.0, top=0.6, bottom=0.4, speck=0.2,
                  speck_scale=7.0),
    "fabric": dict(rough=0.95, var=0.1, strokes=0.08, stroke_scale=30.0, top=0.12),
    "rubber": dict(rough=0.9, var=0.05, top=0.1),
    "roof": dict(rough=0.85, var=0.12, strokes=0.25, stroke_axis="y", stroke_scale=11.0, top=0.12),
    "wall": dict(rough=0.9, var=0.1, strokes=0.08, stroke_scale=4.0, top=0.1, grime=0.3, grime_h=1.2),
    "field": dict(rough=0.95, var=0.2, strokes=0.25, stroke_axis="x", stroke_scale=3.0, top=0.05, hue=0.08),
    "screen": dict(rough=0.3),
}


# ---------------------------------------------------------------- шум

def _hash(ix, iy, iz, seed):
    h = (ix.astype(np.int64) * 73856093) ^ (iy.astype(np.int64) * 19349663) ^ (iz.astype(np.int64) * 83492791)
    h = (h + seed * 2654435761) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    h = h ^ (h >> 16)
    return (h & 0xFFFFFF).astype(np.float32) / float(0xFFFFFF)


def vnoise(p, seed=0):
    """Гладкий шум значений в точках p (N, 3), результат в [-1, 1]."""
    i = np.floor(p)
    f = p - i
    u = f * f * (3 - 2 * f)
    i = i.astype(np.int64)
    out = np.zeros(len(p), np.float32)
    for dx in (0, 1):
        wx = u[:, 0] if dx else 1 - u[:, 0]
        for dy in (0, 1):
            wy = u[:, 1] if dy else 1 - u[:, 1]
            for dz in (0, 1):
                wz = u[:, 2] if dz else 1 - u[:, 2]
                out += wx * wy * wz * _hash(i[:, 0] + dx, i[:, 1] + dy, i[:, 2] + dz, seed)
    return out * 2 - 1


def fbm(p, octaves=4, seed=0):
    total = np.zeros(len(p), np.float32)
    amp, norm = 1.0, 0.0
    for o in range(octaves):
        total += amp * vnoise(p * (2.0 ** o), seed + o * 17)
        norm += amp
        amp *= 0.5
    return total / norm


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def lin(hex_or_rgb):
    """Цвет sRGB (hex или 0..1) → линейный numpy-вектор."""
    c = lp.hex_color(hex_or_rgb) if isinstance(hex_or_rgb, str) else hex_or_rgb
    return np.array(lp.srgb_to_linear(c), np.float32)


def to_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(c, 1 / 2.4) - 0.055)


WARM = lin("#FFD7A0")
COOL = lin("#3A3A78")


# ---------------------------------------------------------------- кисть

def painterly(base, P, N, ao, *, scale=1.0, var=0.1, hue=0.04, strokes=0.06, stroke_axis=None,
              stroke_scale=6.0, top=0.15, bottom=0.25, grime=0.0, grime_h=0.8, ground=0.0, speck=0.0,
              speck_scale=8.0, ao_k=0.6, seed=0, rough=None):
    """Нарисовать цвет по основному цвету base, положению P и нормали N
    (всё в осях Blender, Z вверх) и затенению ao (0 — тень, 1 — открыто)."""
    c = base.copy()
    q = P * scale
    # крупные пятна: светлее/темнее и чуть теплее/холоднее
    big = fbm(q * 0.35, 3, seed)
    c *= (1 + var * big)[:, None]
    tint = fbm(q * 0.22 + 31.7, 2, seed + 5)
    c *= (1 + hue * tint[:, None] * np.array([1.0, 0.25, -0.9], np.float32))
    # мазки: вытянутый вдоль оси шум
    if strokes > 0:
        stretch = np.array([1.0, 1.0, 1.0], np.float32) * stroke_scale
        if stroke_axis:
            stretch["xyz".index(stroke_axis)] *= 0.12
        s = fbm(q * stretch, 3, seed + 11)
        c *= (1 + strokes * s)[:, None]
    # точки-«дабы» другого тона (листва, лишайник на камне)
    if speck > 0:
        d = vnoise(q * speck_scale, seed + 23)
        light = smoothstep(0.45, 0.75, d)
        dark = smoothstep(0.5, 0.8, -d)
        c = c * (1 + speck * light)[:, None] * (1 - speck * 0.7 * dark)[:, None]
    # светлый верх (рисованный свет сверху) и тёмный низ
    nz = N[:, 2]
    tz = np.clip(nz, 0, 1) ** 1.5
    c = c * (1 + top * tz)[:, None] + (top * 0.12 * tz)[:, None] * WARM
    c *= (1 - bottom * np.clip(-nz, 0, 1))[:, None]
    # грязь у земли
    if grime > 0:
        g = smoothstep(ground, ground + grime_h, P[:, 2])
        c *= (1 - grime + grime * g)[:, None]
    # затенение с холодным оттенком
    occ = np.clip(ao, 0, 1) ** 1.3
    c = c * (1 - ao_k + ao_k * occ)[:, None] + ((1 - occ) * ao_k * 0.04)[:, None] * COOL
    return np.clip(c, 0, 1)


# ---------------------------------------------------------------- разметка

def tag(obj, kind, color, emission=None, strength=1.0, alpha=None):
    """Пометить деталь: вид поверхности и основной цвет (hex или sRGB 0..1).
    kind="glow" — светится (emission, strength); kind="glass" — стекло (alpha)."""
    obj["kind"] = kind
    rgb = lp.hex_color(color) if isinstance(color, str) else tuple(color)
    obj["base"] = rgb
    if emission is not None:
        obj["emission"] = lp.hex_color(emission) if isinstance(emission, str) else tuple(emission)
        obj["strength"] = strength
    if alpha is not None:
        obj["alpha"] = alpha
    obj.data.materials.clear()
    _apply_modifiers(obj)
    me = obj.data
    attr = me.color_attributes.get("base") or me.color_attributes.new("base", "FLOAT_COLOR", "CORNER")
    lin_c = (*lp.srgb_to_linear(rgb), 1.0)
    data = np.tile(np.array(lin_c, np.float32), len(me.loops))
    attr.data.foreach_set("color", data)
    return obj


def _apply_modifiers(obj):
    if not obj.modifiers:
        return
    bpy.context.view_layer.objects.active = obj
    for m in list(obj.modifiers):
        bpy.ops.object.modifier_apply(modifier=m.name)


def smooth(obj, on=True):
    for p in obj.data.polygons:
        p.use_smooth = on
    return obj


# ---------------------------------------------------------------- запекание

def _setup_cycles():
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.use_denoising = False
    if sc.world is None:
        sc.world = bpy.data.worlds.new("World")
    sc.world.use_nodes = True
    bg = sc.world.node_tree.nodes.get("Background")
    if bg:
        bg.inputs["Color"].default_value = (1, 1, 1, 1)
        bg.inputs["Strength"].default_value = 1.0


def _bake_material(img):
    m = bpy.data.materials.new("bake_tmp")
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    emit = nt.nodes.new("ShaderNodeEmission")
    attr = nt.nodes.new("ShaderNodeVertexColor")
    attr.layer_name = "base"
    geo = nt.nodes.new("ShaderNodeNewGeometry")
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = img
    nt.nodes.active = tex
    nt.links.new(emit.outputs["Emission"], out.inputs["Surface"])
    return m, nt, emit, attr, geo, tex


def _pixels(img):
    a = np.empty(img.size[0] * img.size[1] * 4, np.float32)
    img.pixels.foreach_get(a)
    return a.reshape(-1, 4)


def _texture_size(obj, density):
    area = sum(p.area for p in obj.data.polygons)
    side = math.sqrt(max(area, 1e-6)) * density * 1.35
    size = 128
    while size < side and size < 2048:
        size *= 2
    return size


def unwrap(obj, mode="smart"):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    me = obj.data
    if not me.uv_layers:
        me.uv_layers.new(name="UVMap")
    if mode == "top":
        # вид сверху: UV = (x, y) в рамке меша (для земли и воды)
        co = np.empty(len(me.vertices) * 3, np.float32)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3)
        lo, hi = co[:, :2].min(0), co[:, :2].max(0)
        idx = np.empty(len(me.loops), np.int64)
        me.loops.foreach_get("vertex_index", idx)
        uv = (co[idx, :2] - lo) / np.maximum(hi - lo, 1e-6)
        me.uv_layers.active.data.foreach_set("uv", uv.astype(np.float32).ravel())
        return
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0.004, area_weight=0.0,
                             scale_to_bounds=False)
    bpy.ops.object.mode_set(mode="OBJECT")


def bake(obj, kind=None, density=90, size=None, ao_distance=1.2, ao_samples=24, uv="smart",
         painter=None, rough=None, **brush):
    """Запечь «нарисованную» текстуру для меша obj (одна текстура на меш).
    painter(base, P, N, ao) — своя кисть вместо painterly (земля, вода)."""
    _setup_cycles()
    kind = kind or obj.get("kind", "plain")
    params = dict(KINDS.get(kind, {}))
    params.update(brush)
    rough = rough if rough is not None else params.pop("rough", 0.8)
    params.pop("rough", None)
    size = size or _texture_size(obj, density)
    unwrap(obj, uv)

    img = bpy.data.images.new(f"{obj.name}_bake", size, size, float_buffer=True, alpha=False)
    img.colorspace_settings.name = "Non-Color"
    m, nt, emit, attr, geo, tex = _bake_material(img)
    obj.data.materials.clear()
    obj.data.materials.append(m)
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    sc = bpy.context.scene
    sc.render.bake.margin = 6
    sc.render.bake.use_clear = True

    passes = {}
    sc.cycles.samples = 1
    for name, socket in (("base", attr.outputs["Color"]), ("pos", geo.outputs["Position"]),
                         ("nrm", geo.outputs["Normal"])):
        nt.links.new(socket, emit.inputs["Color"])
        bpy.ops.object.bake(type="EMIT")
        passes[name] = _pixels(img)[:, :3].copy()
    sc.cycles.samples = ao_samples
    sc.world.light_settings.distance = ao_distance
    bpy.ops.object.bake(type="AO")
    ao = _pixels(img)[:, 0].copy()

    base, P, N = passes["base"], passes["pos"], passes["nrm"]
    n_len = np.linalg.norm(N, axis=1, keepdims=True)
    N = N / np.maximum(n_len, 1e-6)
    if painter:
        col = painter(base, P, N, ao)
    else:
        col = painterly(base, P, N, ao, **params)
    rgba = np.concatenate([to_srgb(col), np.ones((len(col), 1), np.float32)], axis=1)

    out = bpy.data.images.new(f"{obj.name}_tex", size, size, alpha=False)
    out.pixels.foreach_set(rgba.astype(np.float32).ravel())
    path = os.path.join(TMP, f"{obj.name}.png")
    out.filepath_raw = path
    out.file_format = "PNG"
    out.save()
    out.colorspace_settings.name = "sRGB"
    bpy.data.images.remove(img)
    bpy.data.materials.remove(m)

    mat = bpy.data.materials.new(f"{obj.name}_mat")
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    t = mat.node_tree.nodes.new("ShaderNodeTexImage")
    t.image = out
    mat.node_tree.links.new(t.outputs["Color"], bsdf.inputs["Base Color"])
    bsdf.inputs["Roughness"].default_value = rough
    obj.data.materials.clear()
    obj.data.materials.append(mat)
    # служебный атрибут цвета в .glb не нужен
    a = obj.data.color_attributes.get("base")
    if a:
        obj.data.color_attributes.remove(a)
    return obj


def simple_material(obj):
    """glow / glass: материал без текстуры."""
    rgb = tuple(obj["base"])
    kind = obj["kind"]
    name = f"{kind}_{obj.name}"
    if kind == "glow":
        em = tuple(obj.get("emission", rgb))
        m = lp.material(name, rgb, roughness=0.5, emission=em, strength=obj.get("strength", 1.0))
    else:
        m = lp.material(name, rgb, roughness=0.08)
        bsdf = m.node_tree.nodes["Principled BSDF"]
        bsdf.inputs["Alpha"].default_value = obj.get("alpha", 0.35)
        m.blend_method = "BLEND"
        m.shadow_method = "NONE"
    obj.data.materials.clear()
    obj.data.materials.append(m)
    a = obj.data.color_attributes.get("base")
    if a:
        obj.data.color_attributes.remove(a)
    return obj


def join(objs, name):
    objs = [o for o in objs if o.type == "MESH"]
    if not objs:
        return None
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1:
        bpy.ops.object.join()
    obj = bpy.context.active_object
    obj.name = name
    return obj


def bake_groups(objs, prefix, density=90, **kw):
    """Склеить детали по виду поверхности и запечь каждую группу.
    Возвращает новые меши. Свечение и стекло — простые материалы, по детали."""
    by_kind = {}
    out = []
    for o in objs:
        k = o.get("kind", "plain")
        if k in ("glow", "glass"):
            out.append(simple_material(o))
        else:
            by_kind.setdefault(k, []).append(o)
    for k, group in by_kind.items():
        smooth_parts = [o for o in group if any(p.use_smooth for p in o.data.polygons)]
        obj = join(group, f"{prefix}_{k}")
        obj["kind"] = k
        bake(obj, k, density=density, **kw)
        out.append(obj)
    return out


def export(path, objects=None):
    """Выгрузить в .glb, текстуры в JPEG."""
    bpy.ops.object.select_all(action="DESELECT")
    for o in (objects or bpy.context.scene.objects):
        o.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        use_selection=True,
        export_apply=True,
        export_yup=True,
        export_lights=False,
        export_cameras=False,
        export_image_format="JPEG",
        export_jpeg_quality=88,
    )
