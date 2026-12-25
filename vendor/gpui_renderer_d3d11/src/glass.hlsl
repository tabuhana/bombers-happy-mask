// Glass: what is behind a pane, bent, frosted and lit. Happy Mask's own; not part of GPUI.
// The lens (from `depth_of` to `dim_of`) is today's Bombers', whose formulas come from liquid-glass-studio.
// See LICENSE-liquid-glass-studio.

cbuffer Glass: register(b2) {
    // In the window's pixels: where the pane is, and the part of it that is drawn. Corner first, then size.
    float4 place;
    float4 part;
    // How far a hole in the pane is from its left, top, right and bottom. All 0 for none.
    float4 hole;
    // How much of the colour lies over what shows through is in `a`.
    float4 tint;
    float2 window_size;
    // Where the picture of what is behind ends, in the window's pixels.
    float2 picture_size;
    float scale;
    float corner;
    float bend;
    float frost;
    float grain;
    // As dark and as light as it may be for the words on it.
    float darkest;
    float lightest;
    float shows;
};

cbuffer Smear: register(b3) {
    float4 smear_part;
    float2 smear_target;
    float2 smear_source;
    // The first and last places in the picture that belong to the pane.
    float4 smear_edge;
    float2 smear_step;
    // 0 only makes the picture smaller.
    float smear_sigma;
    float smear_radius;
};

Texture2D<float4> behind: register(t0);
SamplerState tap: register(s0);

float4 corner_of(uint id, float4 rect, float2 size) {
    float2 at = rect.xy + rect.zw * float2(float(id & 1u), 0.5 * float(id & 2u));
    return float4(at / size * float2(2.0, -2.0) + float2(-1.0, 1.0), 1.0, 1.0);
}

float4 glass_smear_vertex(uint id: SV_VertexID): SV_Position {
    return corner_of(id, smear_part, smear_target);
}

float4 smear_at(float2 uv) {
    return behind.SampleLevel(tap, clamp(uv, smear_edge.xy, smear_edge.zw), 0.0);
}

float4 glass_smear_fragment(float4 at: SV_Position): SV_Target {
    float2 uv = at.xy * smear_source;
    if (smear_sigma <= 0.0) {
        float2 aside = float2(smear_step.x, -smear_step.y);
        return 0.25 * (smear_at(uv - smear_step) + smear_at(uv + smear_step) + smear_at(uv - aside) + smear_at(uv + aside));
    }
    float falls = -1.0 / (2.0 * smear_sigma * smear_sigma);
    float4 sum = smear_at(uv);
    float total = 1.0;
    for (float i = 1.0; i <= smear_radius; i += 2.0) {
        float first = exp(i * i * falls);
        float second = exp((i + 1.0) * (i + 1.0) * falls);
        float both = first + second;
        float2 off = smear_step * ((i * first + (i + 1.0) * second) / both);
        sum += (smear_at(uv + off) + smear_at(uv - off)) * both;
        total += 2.0 * both;
    }
    return sum / total;
}

static const float BAND = 40.0;
static const float IOR = 1.4;
static const float REACH = 106.0;
static const float DISPERSION = 0.1;
static const float LIGHT = 1.08;
static const float FRESNEL = 0.14;
static const float GLARE_TOP = 1.08;
static const float GLARE_BOTTOM = 0.864;
static const float GLARE_POWER = 1.1;
static const float RIM = 0.432;
// Bombers' panes are big. On bars and frames as narrow as these a full shine is a white line.
static const float SHINE = 0.5;
static const float LIFT = 0.08;
static const float PI = 3.141592653589793;

// How far inside a rounded box a place is, and which way is out.
float depth_of(float2 at, float2 middle, float r, out float2 normal) {
    float2 q = abs(at) - (middle - r);
    float2 way = float2(at.x < 0.0 ? -1.0 : 1.0, at.y < 0.0 ? -1.0 : 1.0);
    if (q.x > 0.0 && q.y > 0.0) {
        normal = way * q / length(q);
        return r - length(q);
    }
    normal = q.x > q.y ? float2(way.x, 0.0) : float2(0.0, way.y);
    return r - max(q.x, q.y);
}

float edge_factor(float depth, float band) {
    if (depth >= band) {
        return 0.0;
    }
    float lean = 1.0 - max(depth, 0.0) / band;
    float incoming = asin(saturate(lean * lean));
    float refracted = asin(sin(incoming) / IOR);
    return -tan(refracted - incoming);
}

float pull_of(float depth, float thin) {
    float band = min(BAND, thin / 2.0);
    float peak = edge_factor(0.0, band);
    float reach = min(REACH, max(0.0, thin - 2.0) / max(peak, 0.0001));
    return reach * edge_factor(depth, band) * bend;
}

float glow_of(float depth) {
    float fade = 1.2 - (max(0.0, depth) / 1500.0) * (500.0 / 30.0) * (500.0 / 30.0);
    return saturate(fade * fade * fade * fade * fade);
}

float shade_of(float ny2) {
    float progress = acos(clamp(1.0 - 2.0 * ny2, -1.0, 1.0)) / PI;
    return 1.0 - smoothstep(0.2475, 0.75, progress);
}

float keep_of(float depth, float ny2, bool top) {
    float glow = glow_of(depth);
    float glare = ny2 <= 0.0 ? 0.0 : saturate(pow((top ? GLARE_TOP : GLARE_BOTTOM) * ny2, GLARE_POWER));
    float spared = 1.0 - FRESNEL * LIGHT * bend * glow;
    return spared * (1.0 - min(1.0, LIGHT * glare * bend * glow * SHINE));
}

float dim_of(float depth, float ny2) {
    return 1.0 - RIM * bend * (1.0 - smoothstep(0.5, 1.5, depth)) * shade_of(ny2);
}

float3 vivid(float3 c, float s) {
    return saturate(lerp(dot(c, float3(0.213, 0.715, 0.072)).xxx, c, s));
}

float lightness(float3 c) {
    float3 straight = c <= 0.04045 ? c / 12.92 : pow(abs(c + 0.055) / 1.055, 2.4);
    return dot(straight, float3(0.2126, 0.7152, 0.0722));
}

// Brought toward the glass's own colour just as far as the words on it need, so on a bright picture it is still that
// colour and not grey. Near the limit this comes on slowly, and leaves no line.
float3 readable(float3 c) {
    float light = max(lightness(c), 0.0001);
    float own = max(lightness(tint.rgb), 0.0001);
    float wanted = light;
    float3 goal = tint.rgb;
    float from = lightest * 0.65;
    if (lightest < 1.0 && light > from) {
        float over = light - from;
        float room = lightest - from;
        wanted = from + room * over / (over + room);
        // Its own colour can be too light itself.
        goal *= pow(min(1.0, wanted * 0.8 / own), 1.0 / 2.2);
    } else if (light < darkest * 1.35) {
        from = min(darkest * 1.35, 1.0);
        wanted = darkest + (from - darkest) * light / from;
        goal = own > wanted ? goal : 1.0;
    }
    float is = pow(light, 1.0 / 2.2);
    float there = pow(max(lightness(goal), 0.0), 1.0 / 2.2);
    float apart = there - is;
    return abs(apart) < 0.0001 ? c : lerp(c, goal, saturate((pow(wanted, 1.0 / 2.2) - is) / apart));
}

// Where nothing of ours is behind it, as over a game, the pane is its own colour.
float3 seen(float2 at) {
    float2 held = clamp(at * scale, 1.0, place.zw - 1.0) + place.xy;
    float4 there = behind.SampleLevel(tap, held / picture_size, 0.0);
    return there.rgb + tint.rgb * (1.0 - there.a);
}

float grain_at(float2 at) {
    float3 p = frac(float3(at.xyx) * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return frac((p.x + p.y) * p.z) - 0.5;
}

// What is left of the window: all but its corners, or all but a hole, which is only round below because its top lies against a bar.
float4 glass_shape_vertex(uint id: SV_VertexID): SV_Position {
    return corner_of(id, part, window_size);
}

float4 glass_shape_fragment(float4 at: SV_Position): SV_Target {
    float2 size = place.zw / scale;
    float2 normal;
    float2 from_middle = (at.xy - place.xy) / scale - size * 0.5;
    if (shows > 0.0) {
        float into = from_middle.y > 0.0 ? depth_of(from_middle, size * 0.5, corner, normal) : size.x * 0.5 - abs(from_middle.x);
        return float4(0.0, 0.0, 0.0, 1.0 - shows * saturate(into * scale + 0.5));
    }
    float depth = depth_of(from_middle, size * 0.5, corner, normal);
    return float4(0.0, 0.0, 0.0, saturate(depth * scale + 0.5));
}

float4 glass_vertex(uint id: SV_VertexID): SV_Position {
    return corner_of(id, part, window_size);
}

float4 glass_fragment(float4 at: SV_Position): SV_Target {
    float2 here = at.xy - place.xy;
    float2 spot = here / scale;
    float2 size = place.zw / scale;
    float2 normal;
    float depth;
    float thin;
    if (any(hole > 0.0)) {
        // Round a hole, the glass begins at the hole's edge.
        float2 inner = size - hole.xy - hole.zw;
        depth = -depth_of(spot - hole.xy - inner * 0.5, inner * 0.5, corner, normal);
        normal = -normal;
        thin = spot.y < hole.y ? hole.y : hole.x;
    } else {
        depth = depth_of(spot - size * 0.5, size * 0.5, corner, normal);
        thin = min(size.x, size.y);
    }
    float cover = saturate(depth * scale + 0.5);
    clip(cover - 0.001);

    float2 pull = -normal * pull_of(depth, thin);
    float apart = DISPERSION * bend;
    float3 glass = float3(seen(spot + pull * (1.0 + apart)).r, seen(spot + pull).g, seen(spot + pull * (1.0 - apart)).b);
    glass = vivid(glass, 1.0 + 0.5 * frost);
    glass = readable(lerp(glass, tint.rgb, tint.a));
    glass += grain_at(floor(here)) * grain;

    float ny2 = normal.y * normal.y;
    float lift = depth - LIFT;
    float keep = keep_of(lift, ny2, normal.y < 0.0);
    float3 lit = (glass * keep + 1.0 - keep) * dim_of(lift, ny2);
    return float4(saturate(lit), cover * shows);
}
