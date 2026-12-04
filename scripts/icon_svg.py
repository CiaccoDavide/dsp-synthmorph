#!/usr/bin/env python3
"""Draw the Synthmorph icon as SVG: eight bands in the part colours (the UI's
PART_COLORS, in part order) run in from the left like spectrogram rows, bend
together and merge into one bright waveform on the right: many parts, one sound.
The tile is the app's dark card on a transparent 1024 canvas, at macOS icon
proportions. scripts/build-icon.sh renders it.

    python3 scripts/icon_svg.py > assets/icon/icon.svg
"""
import math

# crates/plugin/src/ui/theme.rs: VIOLET, CYAN, AMBER, ROSE, LIME, SKY, ICE, WHITE
COLORS = ["#a78bfa", "#5eead4", "#fbbf24", "#f472b6", "#a3e635", "#7dd3fc", "#c4f1ff", "#f4f1ff"]
SIZE, TILE, RADIUS = 1024, 824, 185
X0 = (SIZE - TILE) / 2
LEFT, MERGE, RIGHT = X0 + 70, 600, X0 + TILE - 60
TOP, BOTTOM, MID = 300, 724, 512


def band(k):
    """Band k's centre line: flat on the left, easing into the middle by MERGE."""
    y0 = TOP + (BOTTOM - TOP) * k / 7
    pts = []
    for i in range(41):
        x = LEFT + (MERGE - LEFT) * i / 40
        t = max(0.0, (x - (LEFT + 120)) / (MERGE - LEFT - 120))
        ease = t * t * (3 - 2 * t)
        # each band carries a little wave of its own, which the merge smooths away
        wob = 10 * math.sin(2 * math.pi * (x - LEFT) / (90 + 9 * k) + k) * (1 - ease)
        pts.append((x, y0 + (MID - y0) * ease + wob))
    return pts


def path(pts):
    return "M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in pts)


def wave():
    """The merged sound: a waveform that grows from the merge to the right edge."""
    pts = []
    for i in range(121):
        x = MERGE + (RIGHT - MERGE) * i / 120
        u = (x - MERGE) / (RIGHT - MERGE)
        amp = 105 * (1 - math.exp(-u * 6))
        y = MID - amp * (math.sin(2 * math.pi * u * 3) + 0.3 * math.sin(2 * math.pi * u * 6 + 0.6)) / 1.2
        pts.append((x, y))
    return pts


def main():
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">']
    out.append("""<defs>
  <linearGradient id="tile" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#1c1830"/><stop offset="1" stop-color="#0b0a12"/>
  </linearGradient>
  <radialGradient id="halo" cx="0.62" cy="0.5" r="0.5">
    <stop offset="0" stop-color="#a78bfa" stop-opacity="0.35"/><stop offset="1" stop-color="#a78bfa" stop-opacity="0"/>
  </radialGradient>
  <linearGradient id="fade" x1="0" y1="0" x2="1" y2="0">
    <stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="0.12" stop-color="#fff" stop-opacity="1"/>
  </linearGradient>
  <mask id="in"><rect width="1024" height="1024" fill="url(#fade)"/></mask>
  <filter id="glow" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="14"/></filter>
  <filter id="soft" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="4"/></filter>""")
    out.append(f'  <clipPath id="clip"><rect x="{X0}" y="{X0}" width="{TILE}" height="{TILE}" rx="{RADIUS}"/></clipPath>\n</defs>')
    out.append(f'<rect x="{X0}" y="{X0}" width="{TILE}" height="{TILE}" rx="{RADIUS}" fill="url(#tile)"/>')
    out.append('<g clip-path="url(#clip)">')
    out.append(f'<rect x="{X0}" y="{X0}" width="{TILE}" height="{TILE}" fill="url(#halo)"/>')
    # faint spectrogram rows behind
    for i in range(14):
        y = X0 + 90 + i * (TILE - 180) / 13
        out.append(f'<line x1="{X0}" y1="{y:.1f}" x2="{X0 + TILE}" y2="{y:.1f}" stroke="#2a2540" stroke-width="2"/>')
    bands = [band(k) for k in range(8)]
    out.append('<g mask="url(#in)" fill="none" stroke-linecap="round">')
    for k, pts in enumerate(bands):
        out.append(f'<path d="{path(pts)}" stroke="{COLORS[k]}" stroke-width="26" opacity="0.55" filter="url(#glow)"/>')
    for k, pts in enumerate(bands):
        out.append(f'<path d="{path(pts)}" stroke="{COLORS[k]}" stroke-width="11"/>')
    out.append("</g>")
    w = path(wave())
    out.append(f'<path d="{w}" fill="none" stroke="#c9b8ff" stroke-width="44" opacity="0.6" filter="url(#glow)" stroke-linecap="round"/>')
    out.append(f'<path d="{w}" fill="none" stroke="#f4f1ff" stroke-width="16" filter="url(#soft)" stroke-linecap="round"/>')
    out.append(f'<path d="{w}" fill="none" stroke="#ffffff" stroke-width="10" stroke-linecap="round"/>')
    out.append(f'<circle cx="{MERGE}" cy="{MID}" r="26" fill="#ffffff" opacity="0.5" filter="url(#glow)"/>')
    out.append("</g>")
    out.append(f'<rect x="{X0 + 1.5}" y="{X0 + 1.5}" width="{TILE - 3}" height="{TILE - 3}" rx="{RADIUS - 1.5}" fill="none" stroke="#3a3256" stroke-width="3"/>')
    out.append("</svg>")
    print("\n".join(out))


if __name__ == "__main__":
    main()
