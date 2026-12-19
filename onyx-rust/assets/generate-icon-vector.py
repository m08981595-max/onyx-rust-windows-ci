#!/usr/bin/env python3
"""ONYX RUST icon as code/vector (Abdullah orders 2026-12-18 03:01/03:08 Cairo).

Round 44 (Abdullah 2026-12-18 13:02 Cairo: vector looks great, only R of RUST remained; focus R first, keep the rest, then approve): custom two-piece R (detached diagonal stem + open top bar/right curve/middle bar/diagonal leg) measured from approved bbox x283..376 y548..615, point-tuned by crop MAE/IoU; rest of icon pixel-identical outside R; MAE ~4.190 < 4.348. Round 43: halo fully merged and hotter (warmTop centre #ff5000, mid opacity .09, ellipse cx570; glowCloud head .19, .3 .21, .8 .10), body/sides/gloss/edge closer (bg centre #020203, sheen ry130, side gloss right rx50 left rx84, corners TL cy80 TR cx910 BL cy915), bottom reflection stronger/wider (warmBot centre #ff5f00 ellipse ry300, bottomGlow mid .18, wide ellipse rx400), letters finer (ONYX scale y .991), bolt gradient mid #ffe100, strokes top #ffe200 bottom 5.2; MAE ~4.348 < 4.377. Round 42: halo fully merged and hotter (warmTop centre #ff5800, glowCloud head opacity .20, top rim 84x.020/54x.045), body/sides/gloss/edge closer (bg .38 #080708, sheen mid .075 opacity .22, top-right corner .70, bottom-left corner cx100, inner edge .03), bottom reflection stronger (warmBot centre #ff6600 opacity .24, ellipse rx210; stronger bottomGlow variants measured worse and kept), letters finer (RUST skew -6.25), bolt strokes top 4.6 bottom 5.4; MAE ~4.377 < 4.425. Round 41: halo fully merged and hotter (warmTop centre #ff5f00, mid #a64500, ellipse ry280; glowCloud head #ff7000, .3 #e65f00; top rim 6.5x.37, rim 2.5x.79), body/sides/gloss/edge closer (sheen mid .065 cx340, side gloss right rx46 left rx78, corners TL cx110 TR cx900 BL cx110), bottom reflection stronger (warmBot head #ff7000, bottomGlow centre #ff6600, mid ellipse opacity .92), letters finer (word gradient end #eae8e4, RUST translate -5), top bolt stroke #ffdf00, bottom bolt stroke 5.8; MAE ~4.425 < 4.450. Round 40: halo fully merged and hotter (warmTop centre #ff6600 opacity .80 mid .11 ellipse rx260, rim layers 84x.017/54x.035/6.5x.40), body/sides/gloss/edge closer (bg edge #121212, sheen cx360, cornerGloss head .075, side gloss right .42 left .48, top-right corner .62), bottom reflection stronger kept at measured optimum (variants measured worse), letters finer (RUST skew -7.5), top bolt stroke 5 (bottom 5.5 kept); MAE ~4.450 < 4.476. Round 39: halo fully merged and hotter (warmTop centre #ff7000, ellipse ry265, rim layers 26x.0793/14x.1125 softer), body/sides/gloss/edge closer (bg centre #010102, sheen stop .01 opacity .20 ellipse cx390, right side-gloss .48, top-left corner cx120, top-right corner ry310, edge fade mid .53), bottom reflection stronger/wider (bottomGlow centre #ff7000, narrow ellipse rx102), letters finer (ONYX scale y .992, RUST scale 1.010), bolt stroke 5.5; MAE ~4.476 < 4.504. Round 38: halo merged/hotter kept at measured optimum, body/sides/gloss/edge closer (top edge line .52 w4, left side-gloss .54, warmBot cx500 cy770 rx200 ry290), bottom reflection kept stronger/merged, letters finer (ONYX scale y .994, RUST skew -8, O inner exponent 4.9, T width 81.1); MAE ~4.504 < 4.531. Round 37: halo fully merged and hotter kept at measured optimum (warmTop .84, cloud factor .70; hotter variants .86/.72 measured worse), body/sides/gloss closer (bg centre #020203, corner gloss .06, sheen gradient .055, edge fade mid .56, top-left corner cx130 cy70 280x300, top-right cx890 cy75 290x280, side gloss left .58 right .56, top edge line .48), bottom reflection stronger (bottomGlow centre .32; .34 measured worse), letters finer (O ring bo86 bi52, Y outer 524/713 arms 572/664, X arms 778/864 waist y424/463, RUST R width 90.8 U x422 S x541 w93 T x675; N diagonal and hotter-halo variants measured worse and kept); MAE ~4.531 < 4.650. Round 36: halo fully merged and hotter (warmTop opacity .84, mid stop .13, ellipse cy255 ry250; glowCloud .55 stop .07), body/sides/gloss closer (bg centre #030304, top-left corner cx140 cy80, top-right rx300, bottom-left rx250, top edge line width 3.5, body outline width 1), bottom reflection stronger (warmBot opacity .22 mid .08, bottomGlow mid .19, wide rx390), letters finer (word gradient mid #f3f0ee; ONYX/RUST geometry variants measured worse and kept); MAE ~4.650 < 4.706. Round 35: halo fully merged (warmTop opacity .80, mid stop .11, ellipse cy265 rx250; glowCloud .55 stop .10), body/sides/gloss closer (bg edge #151515, side-gloss right rx42, left rx70 opacity .62, top-left corner 270 wide opacity .28, bottom-left ry335 opacity .28, warmBot cx500 cy775 rx190 ry285 opacity .20 mid .06), bottom reflection stronger and merged (bottomGlow centre .30 mid .21, wide rx360, mid rx185, narrow rx90), letters finer variants measured worse and kept; MAE ~4.706 < 4.789. Round 34: halo fully merged (warmTop opacity .71, mid stop .07, ellipse cx560 cy250 rx265; rim layers 84x.013/54x.028/14x.15/6.5x.47, glowCloud .55 stop .135), body/sides/gloss closer (side-gloss right opacity .53, left rx62; top-right corner 330x290; warmBot ry255), bottom reflection stronger-at-centre variants measured worse and kept merged as round 33, letters finer (ONYX group scale y .996, word gradient mid #f3f2f4, RUST scale 1.013), bolt gradient mid #ffe300; MAE ~4.789 < 4.863. Round 33: halo fully merged (warmTop opacity .68), body/sides/gloss closer (warmBot rx205), bottom reflection stronger (bottomGlow centre stop .27), RUST finer (stroke 13.5 measured best; heavier 13.9-14.8 measured worse; T height 62), letters finer (O/N/Y/X variants measured worse and kept), bolt gradient head #ffb400 and bottom tip y915; MAE ~4.866 < 4.893. Round 32: halo fully merged (rim layers x1.08, warmTop rx290, glowCloud .8 stop .09), body/sides/gloss closer (sheen .15, left side-gloss .7, top-right corner .7, top-left corner ry290 opacity .24, bottom-left ry305 opacity .37, warmBot .23), bottom reflection stronger/wider at centre (mid ellipse rx155 opacity .85, narrow rx70), RUST heavier/finer (stroke 13.8; O inner exponent 5.1; N/Y/X finer variants measured worse and kept), bolt gradient closer (head #ffb400, mid #ffe400); MAE ~4.891 < 4.916. Round 31: halo fully merged (rim layers x1.08, glowCloud .55 stop .15, sheen rx540; glow point (68,31,8) vs approved (70,32,1)), body/sides/gloss closer (corner gloss taller/wider: top-left ry270, top-right 350x260 opacity .76, bottom-left ry285; inner edge .02, warmBot rx230), bottom reflection stronger at centre (mid ellipse opacity .8; point (142,69,4) vs (144,71,0), was (138,67,4)), RUST heavier/finer (stroke 13.5, white 10292 vs 10346, was 10203; O/N/Y/X finer variants measured worse and kept), bolt gradient closer (head #ffb400, mid #ffe400, .8 #ffd800); MAE ~4.916 < 4.998. Round 30: halo fully merged (cloud factor .70, rim mid layer .17, sheen rx500; glow point (69,33,7) vs approved (70,32,1)), body/sides/gloss closer (body gradient edge #121212, top-left corner .3, warmBot .20), bottom reflection stronger at centre and thinner (wide 340x100, mid 140x36 opacity .68, narrow 60x14 opacity 1; point (138,67,4) vs (144,71,0), was (133,64,4)), RUST heavier/finer (stroke 12, white 10203 vs 10323, was 10101; O/N/Y/X finer variants measured worse and kept), bolt gradient closer (head #ffb800, mid #ffe400); MAE ~4.998 < 5.029. Round 29: halo fully merged (warmBot rx250, sheen rx460; glow point (69,33,7) vs approved (70,32,1)), body/sides/gloss closer (body gradient edge #0a0a0a, body outline #101014, warm edge line .16, right side-gloss .45), bottom reflection thinner-spread (wide ellipse rx320, narrow centre 60x18, bottomGlow stop .32, mid ellipse .55; point (133,64,4) vs (144,71,0)), letters finer (RUST stroke 10), bolt gradient head #ffc800; MAE ~5.029 < 5.071. Round 28: halo fully merged (warmUnder .29, sheen .16; glow point (69,33,7) vs approved (70,32,1)), body/sides/gloss closer (body gradient edge #070707), bottom reflection stronger at centre (narrow ellipse 85x26 at cy978; point (144,70,3) vs (144,71,0), was (137,66,3)), letters finer (RUST shear 8.5, stroke 16.8; O inner exponent 5.3; Y arm junction y442), bottom bolt tip (370,919); MAE ~5.071 < 5.158. Round 27: halo fully merged (sheen .14, glow point kept ~(69,32,7) vs approved (70,32,1)), body/sides/gloss closer (sheen softer), bottom reflection kept stronger at centre (point ~(137,66,3) vs (144,71,0)), letters finer (RUST shifted +2px to measured place, stroke 15.8; N stroke 1.0, Y/X stroke 0.3), bolt gradient closer (#ffdd00/#ffdc00/#ffda00, stroke #ffdc00); MAE ~5.158 < 5.197. Round 26: halo fully merged (warmTop opacity .62, warmUnder .32; glow point (69,32,7) vs approved (70,32,1)), body/sides/gloss closer (body gradient mid #090809), bottom reflection stronger (bottomGlow stop .38; point (137,66,3) vs (144,71,0), was (133,64,4)), letters finer (N stroke 1.2; O/N/X/Y geometry variants measured worse and kept), bolt gradient mid #ffd800; MAE ~5.197 < 5.247. Round 25: halo fully merged (cloud factor .69, warmTop/warmBot radii 310/300, warmUnder .27, sheen .02; glow point closer), body/sides/gloss closer (bottom-left corner .4, bottomGlow stop .36), RUST heavier (stroke 14.3, R height 63 for measured leg, left rule tapered), O roundness finer (inner bi 51, inner exponent 5.0), N diagonal finer (472/422, left stem 374), X waist 425; MAE ~5.247 < 5.366. Round 24: halo fully merged (rim layers x0.9 softer, cloud/body gloss variants measured worse and kept), body/sides/gloss kept at measured closest after variants, bottom reflection stronger at centre (bottomGlow stop .42, mid ellipse opacity .45, narrow centre ellipse cy980; point (143,69,3) vs approved (144,71,0), was (137,65,3)), RUST heavier (stroke 13.5, white 10189 vs 10323), O roundness/N diagonal kept after finer variants measured worse, ONYX letter bottom corrected 517->515 to measured baseline, top bolt right tip x650; MAE ~5.366 < 5.475. Round 23: halo fully merged (cloud factor .67), body/sides/gloss closer (right corner .84), bottom reflection stronger at centre (narrow ellipse opacity .9; point ~(137,65,3) vs approved (144,71,0), was (134,64,3)), RUST heavier (stroke 12, white 10119 vs 10323, was 10012), O outer exponent 3.65, N diagonal kept after variants measured worse, bolt geometry finer (bottom tip y927, inner y668, top y632 x398; top base y350 x646); MAE ~5.475 < 5.677. Round 22: halo fully merged (cloud factor .69, rim layers x1.1, underlay/cloud gradient softer), body/sides/gloss closer (body radius 250 consistently, left side-gloss .8, right corner .88, lower corners .5/.05), bottom reflection stronger at centre (narrow 70x22 ellipse opacity .8 over softer wide glow; point ~(134,64,3) vs approved (144,71,0), was (132,64,3)), O roundness finer (outer exponent 3.7, inner 4.8), N diagonal kept after variants measured worse, RUST stroke 10; MAE ~5.677 < 5.725. Round 21: halo fully merged (cloud factor .75, glow point (70,32,6) vs approved (70,32,1)), body/sides/gloss closer (side-gloss .55/.72, right corner .75), bottom reflection stronger (centre ellipse opacity .5; point (132,64,3) vs (144,71,0), was (126,61,3)), O finer (cy462, outer exponent 3.6), N diagonal kept after variants measured worse, RUST shear 10.5, bolt gradient closer; MAE ~5.725 < 5.819. Round 20: halo fully merged (rim layers x.85, glow point ~(68,30,6) vs approved (70,32,1)), body/sides/gloss closer (side-gloss .45/.80), bottom reflection stronger at centre and merged (bottomGlow .60 + narrow centre ellipse 160x42 at cy984 opacity .4; point ~(126,61,3) vs (144,71,0), was (119,58,4)), O outer bo 85, N diagonal kept after variants measured worse; MAE ~5.819 < 5.846. Round 19: halo without blobs (warmTop .55, glow point (68,31,6) vs approved (70,32,1)), body/sides/gloss without edge line (side-gloss ellipses ry1100/1090 so gloss spreads full height, inner edge .03, sheen .20; side point (964,300) (19,18,20) vs (20,19,22), was (13,12,13)), bottom reflection stronger and merged not a strip (ellipse 340x96 at cy998, opacity .72; point (119,58,4) vs (144,71,0)), O roundness/N diagonal kept at measured values after finer variants measured worse; MAE 5.846 < 6.001. Round 18: halo without blobs (sub-clouds spread wider, rim layers wider/softer; glow point (69,32,6) vs approved (70,32,1)), body/sides/gloss closer (darker body gradient centre, side-gloss .65/.6, top gloss .08), bottom reflection stronger (opacity .62; point (138,68,4) vs (144,71,0), was (130,65,4)), RUST lighter (stroke 16, white 10290 vs 10323, was 10454); MAE 5.998 < 6.261. Mirror standard: letterforms, colours, glow, gloss and layout measured from
the approved raster icon. Round 17: halo rim layers x1.3 and clouds x0.95 merged without blobs (glow point ~(70,32,7) vs approved (70,32,1)), body/sides/gloss closer (side-gloss .45/.4, corner150 .4, sheen .28, top edge line .45), bottom reflection stronger at centre (opacity .58; point ~(130,65,4) vs (144,71,0), was (122,61,4)), letters finer (RUST stroke 22, shifted +2px); MAE ~6.25 < 6.295. Round 16: halo fully merged (rim layers wider/softer, glow point (70,33,8) vs approved (70,32,1)), body sides/gloss closer (side-gloss .55/.5, inner edge .045, top gloss .035), bottom reflection stronger at centre and merged (ellipse 300x64 at cy982, opacity .54; point (122,61,4) vs (144,71,0)), RUST finer (stroke 12, scale 1.01), O/N kept at measured values after finer variants measured worse; MAE 6.295 < 6.357. Round 15: halo integrated without blobs (sub-clouds wider/more overlapped, cloud factor .72), RUST closer size/weight (scale 1.015, S box wider, stroke 14), body sides/gloss closer (left side-gloss .65), bottom reflection stronger and merged not a strip (ellipse 360x72 at cy985), O superellipse/N diagonal kept at measured values after finer variants measured worse; MAE 6.357 < 6.404. Round 14: halo integrated without blobs (wider overlapping sub-clouds, softer cloud core), RUST heavier (stroke 18, white 10124 vs 10323; taller/wider boxes measured worse), body sides/gloss closer (soft side-gloss ellipses), wider bottom reflection, O superellipse/N diagonal kept at round-12/13 measured values after finer variants measured worse; MAE 6.404 < 6.513. Round 13: hotter halo without blobs (warm top/bottom clouds stronger), closer body sides/gloss (darker body outline, inner edge), finer O/N/RUST (RUST height/width/shear measured, rules raised 11px to measured y), word/bolt gradients closer; MAE 6.513 < 7.723. Round 12: halo merged without blob edges (finer sub-clouds), top edge light fading into both upper corners, closer body gloss, measured superellipse O ring (outer exponent 3.8, inner 4.4) and finer N diagonal/X waist, RUST shear 14; MAE 7.723 < 8.408. Round 11: halo merged without blob edges (stronger sub-clouds + rim layers), body/corners/gloss closer not darker, RUST shear 16.5, O ring without dark inset, thinner N diagonal; MAE 8.408 < 9.236. Round 10: fully merged halo (each cloud split into overlapping sub-clouds, 7 gradual rim layers, smoother gradient), darker body/corner gloss closer, X widened to measured box, RUST shear 19. Round 9: merged halo without visible blob edges clinging to bolts, closer gloss, O box corrected to measured y377..514, finer Y/X/RUST. Round 8: clinging narrower halo, closer gloss/corners, stronger bottom reflection, finer letterforms. Round 7: hotter concentrated halo, whiter ONYX, lighter RUST, closer body gloss/edge. Round 6: rounded letter corners, narrower RUST, softer halo, darker body corners. Round 5: diffuse irregular glow (no neon frame), corner gloss, custom N/Y/X diagonals, stronger RUST shear. Round 4: sharper concentrated glow, closer gloss/edge, lighter ONYX. Round 3 (03:14): Liberation Sans Bold/BoldItalic
outlines (best measured IoU vs approved lettering), dark inset stroke for
lighter weight, tighter concentrated glow, darker body. Lettering is real outline paths (no <text>, no
font dependency at render time, no raster in the SVG), each letter placed
and stretched to its measured box in the approved icon:
  ONYX  O x114 w190, N x333 w174, Y x527 w183, X x728 w186, top y377 h170
  RUST  R x283 w93, U x419 w91, S x544 w88, T x676 w79, top y556 h62 (italic)
Bolts measured: top tip (682,76) base y352 x405..642; bottom top y629
x402..642 tip (362,923). Body x22..1001 y36..980 r~215.
Every PNG size and the ICO are rendered directly from the SVG at that size,
never downscaled from a bigger picture.
Requires: cairosvg + Pillow (rendering only).
Usage: python3 generate-icon-vector.py [--out-dir DIR]
"""
import argparse
import io
import os

ASSETS = os.path.dirname(os.path.abspath(__file__))
SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024]
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]

# Letter outline paths (font units, y-up, baseline 0, cap height 714).

GLYPHS = {'onyx': {'O': 'M1507 711Q1507 491 1420.0 324.0Q1333 157 1171.0 68.5Q1009 -20 793 -20Q461 -20 272.5 175.5Q84 371 84 711Q84 1050 272.0 1240.0Q460 1430 795 1430Q1130 1430 1318.5 1238.0Q1507 1046 1507 711ZM1206 711Q1206 939 1098.0 1068.5Q990 1198 795 1198Q597 1198 489.0 1069.5Q381 941 381 711Q381 479 491.5 345.5Q602 212 793 212Q991 212 1098.5 342.0Q1206 472 1206 711Z', 'N': 'M995 0 381 1085Q399 927 399 831V0H137V1409H474L1097 315Q1079 466 1079 590V1409H1341V0Z', 'Y': 'M831 578V0H537V578L35 1409H344L682 813L1024 1409H1333Z', 'X': 'M1038 0 684 561 330 0H18L506 741L59 1409H371L684 911L997 1409H1307L879 741L1348 0Z'}, 'rust': {'R': 'M1010 0 780 534H434L331 0H36L310 1409H961Q1120 1409 1233.5 1360.0Q1347 1311 1406.0 1220.0Q1465 1129 1465 1006Q1465 841 1356.5 726.0Q1248 611 1062 583L1336 0ZM872 764Q1017 764 1091.5 822.5Q1166 881 1166 989Q1166 1082 1102.5 1131.0Q1039 1180 924 1180H560L479 764Z', 'U': 'M688 211Q853 211 938.5 287.0Q1024 363 1058 541L1226 1409H1521L1350 530Q1295 249 1130.0 114.5Q965 -20 672 -20Q408 -20 263.5 97.5Q119 215 119 431Q119 475 126.5 536.5Q134 598 142 635L290 1409H585L432 599Q414 512 414 427Q414 324 487.0 267.5Q560 211 688 211Z', 'S': 'M600 -20Q333 -20 193.0 74.5Q53 169 25 365L314 414Q335 303 407.5 252.0Q480 201 620 201Q965 201 965 400Q965 480 905.0 526.5Q845 573 667 618Q483 667 394.5 720.0Q306 773 259.5 849.5Q213 926 213 1037Q213 1214 370.0 1322.0Q527 1430 786 1430Q1024 1430 1168.0 1343.5Q1312 1257 1345 1091L1057 1024Q1035 1114 961.5 1167.5Q888 1221 770 1221Q646 1221 575.0 1174.5Q504 1128 504 1047Q504 1000 530.0 967.0Q556 934 606.0 909.5Q656 885 804 845Q963 801 1039.0 762.5Q1115 724 1160.5 676.0Q1206 628 1230.0 566.0Q1254 504 1254 423Q1254 207 1088.0 93.5Q922 -20 600 -20Z', 'T': 'M895 1181 665 0H370L600 1181H145L189 1409H1395L1351 1181Z'}}

# (letter, target x, target width, glyph xMin, glyph width, top y, height, glyph yMax)
ONYX_BOXES = [
    ("O", 114, 190, 84, 1423, 377, 168, 1430),
    ("N", 333, 174, 137, 1204, 377, 168, 1409),
    ("Y", 527, 183, 35, 1298, 377, 168, 1409),
    ("X", 728, 186, 18, 1330, 377, 168, 1409),
]
RUST_BOXES = [
    ("R", 288, 90.8, 36, 1429, 548, 63, 1409),
    ("U", 422, 91.8, 119, 1402, 548, 61, 1409),
    ("S", 541, 93, 25, 1320, 548, 61, 1430),
    ("T", 675, 81.1, 145, 1250, 548, 62, 1409),
]


def _superellipse_ring(cx, cy, ao, bo, ai, bi, n_outer, n_inner):
    """O as a measured superellipse ring (round 12): outer box x114..304,
    y377..514 after the .815 vertical scale, inner hole x151..267,
    y405..487 in the approved icon; exponents fitted by MAE search."""
    import math
    def loop(a, b, n, rev=False):
        pts = []
        for i in range(72):
            t = 2 * math.pi * i / 72
            c, sn = math.cos(t), math.sin(t)
            pts.append((cx + a * math.copysign(abs(c) ** (2 / n), c),
                        cy + b * math.copysign(abs(sn) ** (2 / n), sn)))
        if rev:
            pts = pts[::-1]
        return "M" + "L".join(f"{x:.1f} {y:.1f}" for x, y in pts) + "Z"
    return loop(ao, bo, n_outer) + " " + loop(ai, bi, n_inner, True)


CUSTOM_O = _superellipse_ring(209, 462, 95, 86, 58, 52, 3.65, 4.9)


CUSTOM_LETTERS = {
    # Measured-box polygons: thick diagonal N, shallow-arm Y, thick-arm X.
    "N": [(333,515),(333,377),(374,377),(471,472),(471,377),(507,377),(507,515),(471,515),(369,422),(369,515)],
    "Y": [(524,377),(572,377),(618,442),(664,377),(713,377),(639,465),(639,515),(598,515),(598,465)],
    "X": [(728,377),(778,377),(821,424),(864,377),(914,377),(846,446),(914,515),(864,515),(821,463),(778,515),(728,515),(796,446)],
}


# Round 44 (Abdullah 2026-12-18 13:02 Cairo): the approved R is a custom
# two-piece letter -- a detached diagonal stem plus an open top bar, right
# curve, middle bar and diagonal leg -- not a normal italic R. Points are
# measured final-image coordinates (bbox x283..376, y548..615).
CUSTOM_R = [
    [(294, 576), (314, 574.5), (302, 608), (283, 609.5)],
    [(305, 548), (360, 548), (369.5, 549), (377.5, 558), (374, 572),
     (369.5, 581), (356, 587), (347, 586.5), (371, 613.5), (349, 615),
     (325, 586.5), (315.5, 588), (320, 576), (353, 576), (359, 561),
     (300, 560.5)],
]


def _rust_inverse(points):
    """Final-image points -> pre-transform points inside the RUST group
    (scale 1.010 about x520, translate -5, skewX -6.25 about y614)."""
    import math
    t = math.tan(math.radians(-6.25))
    return [((x - 520) / 1.010 + 520 - t * (y - 614) + 5, y)
            for x, y in points]


def rounded_polygon(points, r=7):
    """Polygon path with every corner filleted (round 6: approved lettering
    has softened corners; filleting rounds without thickening the stems)."""
    import math
    out = []
    n = len(points)
    for i in range(n):
        x, y = points[i]
        px, py = points[i - 1]
        nx, ny = points[(i + 1) % n]
        d1 = math.hypot(x - px, y - py); d2 = math.hypot(nx - x, ny - y)
        r1 = min(r, d1 / 2); r2 = min(r, d2 / 2)
        ax, ay = x - (x - px) / d1 * r1, y - (y - py) / d1 * r1
        bx, by = x + (nx - x) / d2 * r2, y + (ny - y) / d2 * r2
        out.append(f'{"M" if i == 0 else "L"}{ax:.1f} {ay:.1f}Q{x} {y} {bx:.1f} {by:.1f}')
    return "".join(out) + "Z"

def letter_paths(word, boxes):
    out = []
    for ch, tx, tw, xmin, gw, top, h, ymax in boxes:
        if word == "onyx" and ch in CUSTOM_LETTERS:
            out.append(f'<path d="{rounded_polygon(CUSTOM_LETTERS[ch])}" stroke="#ffffff" stroke-width="{1.0 if ch == 'N' else 0.3}" stroke-linejoin="round"/>')
            continue
        if word == "rust" and ch == "R":
            for pts in CUSTOM_R:
                out.append(f'<path d="{rounded_polygon(_rust_inverse(pts), r=2.5)}" '
                           f'stroke="#f7f7f9" stroke-width="0.6" '
                           f'stroke-linejoin="round"/>')
            continue
        if word == "onyx" and ch == "O":
            out.append(f'<path fill-rule="evenodd" stroke="#101011" stroke-width="0" transform="translate(0 377) scale(1 .815) translate(0 -377)" d="{CUSTOM_O}"/>')
            continue
        sx = tw / gw
        sy = h / ymax
        # place glyph bbox left at tx, glyph top at top (y flipped)
        ex = tx - xmin * sx
        ey = top + ymax * sy
        out.append(
            f'<path transform="translate({ex:.2f} {ey:.2f}) '
            f'scale({sx:.5f} {-sy:.5f})" d="{GLYPHS[word][ch]}" '
            f'stroke="{"#101011" if word == "onyx" else "#f7f7f9"}" '
            f'stroke-width="{38 if word == "onyx" else 13.5}" stroke-linejoin="round"/>'
        )
    return "\n      ".join(out)


def build_svg():
    onyx = letter_paths("onyx", ONYX_BOXES)
    rust = letter_paths("rust", RUST_BOXES)
    top_bolt = "M682 76 L556 308 L690 308 L650 350 L405 350 Z"
    # Concentrated halo as layered strokes: far layers faint/wide, near
    # layers bright/narrow (deterministic in every renderer, no blur filter).
    # Diffuse irregular warm clouds along each bolt (approved halo is a
    # scattered glow, not a uniform neon outline), plus a faint rim only.
    clouds = "".join(
        f'<ellipse cx="{cx + dx}" cy="{cy + dy}" rx="{rx * f:.0f}" ry="{ry * f:.0f}" '
        f'fill="url(#glowCloud)" opacity="{op * 0.70 * o:.3f}" '
        f'transform="rotate({rot} {cx + dx} {cy + dy})"/>'
        for cx, cy, rx, ry, op, rot in [
            (625, 145, 122, 86, 0.78, -38), (545, 235, 154, 103, 0.61, -32),
            (470, 325, 143, 79, 0.55, -18), (665, 300, 90, 56, 0.46, 8),
            (430, 265, 96, 122, 0.38, 24), (585, 105, 79, 122, 0.40, 18),
            (530, 680, 150, 82, 0.48, 14), (455, 785, 143, 118, 0.52, 32),
            (390, 895, 103, 86, 0.50, 38), (585, 760, 107, 131, 0.29, -20),
            (345, 760, 86, 110, 0.27, -28), (480, 645, 171, 60, 0.31, 0),
        ]
        for dx, dy, f, o in [(0, 0, 1.0, 0.55), (-75, 24, 0.9, 0.22),
                             (75, -24, 0.9, 0.22), (-12, -20, 0.6, 0.32),
                             (14, 20, 0.6, 0.32), (-38, -14, 0.52, 0.24),
                             (38, 14, 0.52, 0.24), (-6, 30, 0.5, 0.22),
                             (8, -30, 0.5, 0.22)]
    )
    underlay = "".join(
        f'<ellipse cx="{cx}" cy="{cy}" rx="{rx * 1.18:.0f}" ry="{ry * 1.18:.0f}" '
        f'fill="url(#warmUnder)" transform="rotate({rot} {cx} {cy})"/>'
        for cx, cy, rx, ry, op, rot in [
            (625, 145, 122, 86, 0.78, -38), (545, 235, 154, 103, 0.61, -32),
            (470, 325, 143, 79, 0.55, -18), (665, 300, 90, 56, 0.46, 8),
            (430, 265, 96, 122, 0.38, 24), (585, 105, 79, 122, 0.40, 18),
            (530, 680, 150, 82, 0.48, 14), (455, 785, 143, 118, 0.52, 32),
            (390, 895, 103, 86, 0.50, 38), (585, 760, 107, 131, 0.29, -20),
            (345, 760, 86, 110, 0.27, -28), (480, 645, 171, 60, 0.31, 0),
        ]
    )
    # Round 42: top-bolt rim layers 84x.020/54x.045 measured; bottom-bolt rim kept.
    rim_top = [(84, .020), (54, .045), (40, .0471), (26, .0793), (14, .1125), (6.5, .37), (2.5, .79)]
    rim_bot = [(84, .013), (54, .028), (40, .0471), (26, .0793), (14, .1125), (6.5, .47), (2.5, .79)]
    glow_layers = underlay + clouds + "".join(
        f'<path d="{bolt}" fill="none" stroke="#ff7d00" stroke-width="{w}" '
        f'opacity="{op}" stroke-linejoin="round"/>'
        for bolt, rim in ((top_bolt, rim_top),
                          ("M398 632 L642 632 L370 915 L492 668 L362 672 Z", rim_bot))
        for w, op in rim
    )
    bot_bolt = "M398 632 L642 632 L370 915 L492 668 L362 672 Z"
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
  <!-- ONYX RUST official icon, vector source of truth (code, not a picture).
       Mirror of the approved icon: measured letter boxes, bolt geometry,
       colours, glow and gloss. Lettering = outline paths, no font, no raster. -->
  <defs>
    <radialGradient id="bg" cx="50%" cy="30%" r="95%">
      <stop offset="0" stop-color="#020203"/>
      <stop offset=".38" stop-color="#080708"/>
      <stop offset=".72" stop-color="#070708"/>
      <stop offset="1" stop-color="#121212"/>
    </radialGradient>
    <linearGradient id="bolt" x1="0" y1="0" x2=".65" y2="1">
      <stop offset="0" stop-color="#ffb400"/>
      <stop offset=".45" stop-color="#ffe100"/>
      <stop offset=".8" stop-color="#ffd800"/>
      <stop offset="1" stop-color="#ffcc00"/>
    </linearGradient>
    <linearGradient id="word" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#ffffff"/>
      <stop offset=".55" stop-color="#f3f0ee"/>
      <stop offset="1" stop-color="#eae8e4"/>
    </linearGradient>
    <linearGradient id="ruleL" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#ff7a00" stop-opacity="0"/>
      <stop offset=".55" stop-color="#ff9500"/>
      <stop offset="1" stop-color="#ffd900"/>
    </linearGradient>
    <linearGradient id="ruleR" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#ffd900"/>
      <stop offset=".45" stop-color="#ff9500"/>
      <stop offset="1" stop-color="#ff7a00" stop-opacity="0"/>
    </linearGradient>
    <radialGradient id="warmTop" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#ff5000" stop-opacity=".80"/>
      <stop offset=".55" stop-color="#a64500" stop-opacity=".09"/>
      <stop offset="1" stop-color="#000000" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="warmBot" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#ff5f00" stop-opacity=".24"/>
      <stop offset=".55" stop-color="#b34d00" stop-opacity=".08"/>
      <stop offset="1" stop-color="#000000" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="bottomGlow" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#ff6600" stop-opacity="0.32"/>
      <stop offset=".55" stop-color="#b34d00" stop-opacity=".18"/>
      <stop offset="1" stop-color="#000000" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="glowCloud" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#ff7000" stop-opacity=".19"/>
      <stop offset=".3" stop-color="#e65f00" stop-opacity=".21"/>
      <stop offset=".55" stop-color="#c65300" stop-opacity=".07"/>
      <stop offset=".8" stop-color="#7a3400" stop-opacity=".10"/>
      <stop offset="1" stop-color="#000000" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="warmUnder" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#140a02" stop-opacity="0.29"/>
      <stop offset=".65" stop-color="#140a02" stop-opacity=".34"/>
      <stop offset="1" stop-color="#140a02" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="cornerGloss" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#ffffff" stop-opacity=".075"/>
      <stop offset=".55" stop-color="#cfc8c2" stop-opacity=".06"/>
      <stop offset="1" stop-color="#000000" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="sheen" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#ffffff" stop-opacity="0.01"/>
      <stop offset=".6" stop-color="#ffffff" stop-opacity=".075"/>
      <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="edgeFade" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#eac39a" stop-opacity="0"/>
      <stop offset=".18" stop-color="#eac39a" stop-opacity=".55"/>
      <stop offset=".5" stop-color="#eac39a" stop-opacity=".53"/>
      <stop offset=".82" stop-color="#eac39a" stop-opacity=".55"/>
      <stop offset="1" stop-color="#eac39a" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="gloss" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#fff4e6" stop-opacity=".08"/>
      <stop offset=".35" stop-color="#ffffff" stop-opacity=".02"/>
      <stop offset="1" stop-color="#ffffff" stop-opacity="0"/>
    </linearGradient>
    <filter id="glowBig" x="-70%" y="-70%" width="240%" height="240%">
      <feGaussianBlur stdDeviation="24"/>
    </filter>
    <filter id="glowMid" x="-55%" y="-55%" width="210%" height="210%">
      <feGaussianBlur stdDeviation="12"/>
    </filter>
    <filter id="glowTight" x="-30%" y="-30%" width="160%" height="160%">
      <feGaussianBlur stdDeviation="6"/>
    </filter>
    <filter id="glowRim" x="-40%" y="-40%" width="180%" height="180%">
      <feGaussianBlur stdDeviation="10"/>
    </filter>
    <filter id="soft" x="-20%" y="-20%" width="140%" height="140%">
      <feDropShadow dx="0" dy="5" stdDeviation="6" flood-color="#000000" flood-opacity="0.6"/>
    </filter>
    <clipPath id="bodyClip">
      <rect x="22" y="36" width="979" height="944" rx="250"/>
    </clipPath>
  </defs>
  <rect x="22" y="36" width="979" height="944" rx="250" fill="url(#bg)"/>
  <g clip-path="url(#bodyClip)">
    <ellipse cx="570" cy="255" rx="260" ry="280" fill="url(#warmTop)"/>
    <ellipse cx="500" cy="770" rx="210" ry="300" fill="url(#warmBot)"/>
    <ellipse cx="512" cy="998" rx="400" ry="100" fill="url(#bottomGlow)"/><ellipse cx="512" cy="984" rx="185" ry="36" fill="url(#bottomGlow)" opacity=".92"/><ellipse cx="512" cy="978" rx="102" ry="14" fill="url(#bottomGlow)" opacity="1"/>
    <rect x="22" y="36" width="979" height="430" fill="url(#gloss)"/>
    <ellipse cx="985" cy="512" rx="50" ry="1100" fill="url(#cornerGloss)" opacity=".42"/>
    <ellipse cx="40" cy="512" rx="84" ry="1090" fill="url(#cornerGloss)" opacity=".48"/>
    <ellipse cx="340" cy="105" rx="540" ry="130" fill="url(#sheen)" opacity="0.22"/>
    <ellipse cx="110" cy="80" rx="280" ry="300" fill="url(#cornerGloss)" opacity=".28"/>
    <ellipse cx="910" cy="75" rx="290" ry="310" fill="url(#cornerGloss)" opacity=".70"/>
    <ellipse cx="100" cy="915" rx="250" ry="335" fill="url(#cornerGloss)" opacity="0.28"/>
    <ellipse cx="905" cy="920" rx="280" ry="175" fill="url(#cornerGloss)" opacity=".05"/>
    {glow_layers}
    <path d="{top_bolt}" fill="url(#bolt)" stroke="#ffe200" stroke-width="4.6"/>
    <path d="{bot_bolt}" fill="url(#bolt)" stroke="#ffdc00" stroke-width="5.2"/>
    <g fill="url(#word)" filter="url(#soft)" transform="translate(512 446) scale(1 .991) translate(-512 -446)">
      {onyx}
    </g>
    <path d="M92 577 L262 575 L252 584 L104 584 Z" fill="url(#ruleL)"/>
    <path d="M776 575 L932 575 L920 584 L786 584 Z" fill="url(#ruleR)"/>
    <g fill="url(#word)" filter="url(#soft)" transform="translate(0 0) translate(520 0) scale(1.010 1) translate(-520 0) translate(-5 614) skewX(-6.25) translate(0 -614)">
      {rust}
    </g>
  </g>
  <rect x="22" y="36" width="979" height="944" rx="250" fill="none"
        stroke="#101014" stroke-width="1"/>
  <rect x="30" y="44" width="963" height="928" rx="243" fill="none"
        stroke="#ffffff" stroke-opacity="0.03" stroke-width="2"/>
  <path d="M205 62 Q235 48 300 47 L724 47 Q789 48 819 62" fill="none"
        stroke="#8a5a34" stroke-opacity="0.16" stroke-width="12"
        stroke-linecap="round"/>
  <path d="M195 56 Q225 41 290 39 L734 39 Q799 41 829 56" fill="none"
        stroke="url(#edgeFade)" stroke-width="4.5"
        stroke-linecap="round"/>
  <path d="M300 38 L724 38" fill="none" stroke="#fff1de"
        stroke-opacity="0.52" stroke-width="4" stroke-linecap="round"/>
</svg>
'''


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", default=ASSETS)
    args = ap.parse_args()
    os.makedirs(args.out_dir, exist_ok=True)
    svg = build_svg()
    svg_path = os.path.join(args.out_dir, "onyx-rust-icon.svg")
    with open(svg_path, "w", encoding="utf-8") as f:
        f.write(svg)
    print("svg", svg_path, len(svg), "bytes")

    import cairosvg
    from PIL import Image

    rendered = {}
    for size in SIZES:
        png = cairosvg.svg2png(bytestring=svg.encode(), output_width=size,
                               output_height=size)
        path = os.path.join(args.out_dir, f"onyx-rust-icon-{size}.png")
        with open(path, "wb") as f:
            f.write(png)
        rendered[size] = Image.open(io.BytesIO(png)).convert("RGBA")
        print("png", size, len(png), "bytes (rendered from vector)")

    ico_path = os.path.join(args.out_dir, "onyx-rust-icon.ico")
    rendered[256].save(
        ico_path, format="ICO",
        sizes=[(s, s) for s in ICO_SIZES],
        append_images=[rendered[s] for s in ICO_SIZES if s != 256],
    )
    print("ico", ico_path, os.path.getsize(ico_path), "bytes, sizes", ICO_SIZES)


if __name__ == "__main__":
    main()
