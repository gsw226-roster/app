# 아바타 몸 이미지

세션 아바타는 "눈 없는 둥근 몸 그림(`src/assets/avatars/*.png`) + 코드로 그린 눈(`src/Avatar.tsx`)"이다. 몸별 눈 위치와 크기는 `src/avatars.ts`의 `FACES`에 있다. 이 문서는 몸 그림을 다시 만드는 방법이다.

## 생성

Grok CLI(1.0.77) 이미지 생성으로 몸마다 한 번 불러 후보 3장을 만든다. 결과는 1024x1024 불투명 PNG다. 저장소 밖 임시 폴더에서 만들고, 동시에 2개까지 돌린다.

```sh
grok -p "Generate 3 separate images with your image generation tool, one generation per image, all from the same description below, and save them as PNG into the current directory as: <name>-1.png <name>-2.png <name>-3.png. Then reply with only the saved file paths. Image: <공통 스타일> The character: <몸 설명>." \
  --cwd <임시 폴더> --permission-mode bypassPermissions --max-turns 20
```

`--tools`로 도구를 제한하면 이미지 도구를 못 찾으니 주지 않는다. 투명 배경을 달라고 하면 체크무늬를 그린 불투명 그림이 나온다(2026-11 시험). 그래서 순수한 초록 배경으로 받아 지운다. Codex CLI(0.171.0)는 ChatGPT 로그인으로 쓸 수 있는 모델에 이미지 도구가 붙지 않아 쓰지 않았다.

공통 스타일(부드러운 3D 점토, 비닐 토이 느낌):

> Soft 3D clay vinyl toy render of one cute chubby character, front view, centered, the whole character visible with a generous empty margin, filling about 70% of the square frame. A clean, simple, bold silhouette that stays readable as a tiny icon. Light bright pastel colors, smooth matte surface with a very clean finish, soft diffuse studio light from the upper left, gentle low-contrast shading, the lower part slightly darker for volume, one small soft highlight on the upper left. Completely blank smooth face: absolutely no eyes, no mouth, no nose, no blush, no facial features at all. No outline, no stroke, no texture, no fur, no glossy shine, no cast shadow, no ground, no text, no accessories, no props. Plain solid flat pure green background #00FF00 with nothing else on it, no gradient, no vignette.

배경을 순수한 초록으로 두는 것은 지우기 쉽게 하려는 것이다. 몸 색은 상태 색(초록, 노랑, 빨강)과 겹치지 않게, 초록 배경과도 헷갈리지 않게 고른다.

몸마다 후보 3장 중 하나를 고른다. 기준은 실루엣이 또렷한지, 얼굴 자리에 눈코입이 없는지, 32px와 18px로 줄여도 무엇인지 알아보는지, 전체가 한 세트로 보이는지(빛 방향, 음영 세기, 채도)다. 2026-11 두 번째 판(36종)은 시험 1장을 빼고 111장을 만들어 골랐다. 강낭콩은 첫 후보들이 콩 모양을 잃어서 아래 설명으로 3장을 더 만들었다.

## 몸별 설명

| 이름 | 설명 |
|---|---|
| acorn | a plump round acorn: a round body in soft pastel apricot with a smooth rounded cap on top in soft pastel caramel brown and a tiny short rounded stem on the cap |
| axolotl | a round chubby axolotl head with three soft rounded feathery gill fronds sticking out on each side, soft pastel pink body with slightly deeper rose pink gills |
| bat | a round chubby body with two small rounded bat wings at the sides and two tiny pointed ears, soft pastel slate blue gray |
| bean | a plump kidney bean shape lying horizontally, wider than tall, clearly curved like a classic kidney bean with a gentle inward dent along the middle of the bottom edge and a smooth rounded top, soft pastel lilac (지금 그림은 이전 세대. 새로 만든 것은 옅고 콩 모양이 약해 되돌렸다) |
| bear | a round chubby head-shaped body about as wide as tall with two small round bear ears on top, soft pastel latte brown |
| blob | a perfectly round chubby ball-shaped body, soft pastel apricot |
| bunny | a round chubby body with two long upright rounded bunny ears, medium soft pastel lilac purple |
| cat | a round chubby head-shaped body with two small rounded triangular cat ears on top, soft pastel pink |
| chick | a plump round baby bird body with a small three-feather tuft on top and two tiny rounded wing nubs at the sides, medium soft pastel apricot orange, no beak |
| cloud | a simple puffy cloud: one wide smooth rounded body, wider than tall, with three or four large soft round bumps only along the top edge, flat-ish rounded bottom, the front surface smooth and unbroken, soft pastel lavender |
| crab | a chubby round crab body, wider than tall, with two big rounded claws raised up on both sides, no legs visible, soft pastel peach orange |
| cupcake | a chubby cupcake with a big round swirled frosting top in soft pastel pink and a short ridged wrapper cup in soft pastel sky blue |
| dino | a plump round blob body with three small soft rounded spikes along the top, no legs, no arms, smooth and simple, soft pastel sky blue |
| drop | a plump water droplet shape with a softly rounded tip pointing up, soft pastel sky blue |
| egg | a plump upright egg shape, soft pastel peach pink |
| elephant | a round chubby elephant head with two big round floppy ears on the sides and a short thick rounded trunk hanging down in the middle, soft pastel periwinkle gray |
| fox | a round chubby fox head with two big tall pointed ears on top and soft fluffy cheek points at the lower sides, soft pastel apricot orange with pale cream lower half of the face and cream ear insides |
| ghost | a plump rounded ghost shape with a soft wavy scalloped bottom edge, soft pastel periwinkle blue |
| heart | a puffy plump rounded heart shape, soft pastel pink |
| hedgehog | a round chubby hedgehog seen from the front: soft rounded spikes all around the top and sides in soft pastel mocha brown, with a big smooth round face area in pale cream |
| jellyfish | a jellyfish with a round dome bell and four short wavy rounded tentacles underneath, soft pastel lilac |
| koala | a round chubby koala head with two big round fluffy-shaped ears sticking out to the left and right sides, soft pastel lavender gray |
| mochi | a wide squished soft rice cake dumpling shape, flattened oval wider than tall, soft pastel rose pink |
| moon | a plump puffy crescent moon shape, thick and rounded, tips pointing up and to the right, soft pastel periwinkle lavender |
| mushroom | a chubby mushroom with a big round dome cap in soft pastel mauve and a short fat stem in pale cream |
| octopus | a round octopus head with four short thick stubby rounded legs at the bottom, simple and chunky, soft pastel peach pink |
| penguin | a plump round baby penguin body with two tiny rounded flippers at the sides, soft pastel slate navy blue back and head, with a big smooth pale cream patch covering the whole front of the face and belly |
| planet | a round chubby planet ball in soft pastel aqua blue with one smooth flat tilted ring around it in soft pastel apricot |
| pudding | a plump custard pudding shape, a rounded dome slightly wider at the bottom, cream body with a soft caramel brown top |
| puppy | a round chubby puppy head with two long floppy rounded ears hanging down the sides, soft pastel tan beige |
| riceball | a plump rounded triangle rice ball shape with very soft corners, soft pastel warm sand beige |
| sheep | a round fluffy sheep: a cloud-like body of big round puffy wool bumps all around in pale cream white, with a smooth oval face in soft pastel latte beige in the middle and two small rounded ears sticking out sideways |
| snail | a chubby snail: a big round spiral shell in soft pastel lilac on its back, and a soft rounded body in pale peach peeking out at the front left with a rounded head, no antennae |
| star | a puffy rounded five-pointed star with very soft rounded points, soft pastel lavender |
| tadpole | a round tadpole with a big round head and a short curved tail swishing to one side, soft pastel periwinkle |
| whale | a chubby round whale seen from the front-side, wider than tall, with a small rounded tail fluke curling up on one side, soft pastel cornflower blue |

## 배경 제거와 크기 맞춤

임시 venv(Pillow, NumPy, SciPy)에서 아래 스크립트를 돌린다: `python cut.py raw/<name>.png src/assets/avatars/<name>.png`. 출력 세 수(가장 큰 내접원의 중심 x, y와 반지름, 0~1)는 `FACES`의 눈 위치를 잡는 출발점이다. 실제 값은 그림을 보고 손으로 맞췄다(버섯은 기둥, 푸딩은 캐러멜 아래, 해파리는 갓, 컵케이크는 컵, 달은 두꺼운 아래쪽, 달팽이는 머리, 고래는 앞쪽, 양과 고슴도치는 가운데 얼굴).

1. 초록 정도 `g - max(r, b)`로 알파를 만든다. 테두리 픽셀의 중앙값을 배경으로 보므로 배경 초록이 조금 어둡거나 고르지 않아도 된다.
2. 가장 큰 덩어리만 남기고 안쪽 구멍을 채운다.
3. 반투명 가장자리 픽셀의 색을 가장 가까운 불투명 픽셀 색으로 바꾼다. 이때 불투명 영역을 원본 기준 6px 깎아서 고른다. 3D 렌더는 몸 테두리에 초록 반사광이 묻어 있어서 바로 옆 픽셀을 쓰면 얇은 초록 띠가 남는다. 초록인 몸은 없으니 초록이 빨강, 파랑보다 큰 곳은 모두 번짐으로 보고 눌러 둔다. 안티에일리어싱은 알파만 맡는다.
4. 몸 둘레 상자로 자르고, 긴 변이 프레임의 96%를 넘지 않으면서 면적의 제곱근이 프레임의 80%가 되게 줄인다(넓적한 몸과 동그란 몸이 비슷한 크기로 보이게). 256x256 투명 PNG(고해상도 화면에서 선명하게. 한 장 60KB 안쪽)의 가로 가운데, 바닥에서 2% 위에 놓는다.

```python
# usage: cut.py <raw.png> <out.png>  -> prints "cx cy r" of the largest inscribed circle (0..1 of the frame)
import sys
import numpy as np
from PIL import Image
from scipy import ndimage as nd

S = 256
src = np.asarray(Image.open(sys.argv[1]).convert("RGB")).astype(np.float32) / 255
r, g, b = src[..., 0], src[..., 1], src[..., 2]
k = g - np.maximum(r, b)  # greenness: ~1 on the key, <=0.05 on every pastel body
border = np.concatenate([k[:8].ravel(), k[-8:].ravel(), k[:, :8].ravel(), k[:, -8:].ravel()])
kb = np.median(border)
lo = 0.12
a = np.clip((kb * 0.8 - k) / (kb * 0.8 - lo), 0, 1)
# Keep only the biggest connected piece (drops stray specks of noise).
lab, n = nd.label(a > 0.5)
if n > 1:
    sizes = nd.sum(np.ones_like(a), lab, range(1, n + 1))
    keep = nd.binary_dilation(lab == (np.argmax(sizes) + 1), iterations=3)
    a = a * keep
# Fill holes so nothing inside the body turns see-through.
a = np.maximum(a, nd.binary_fill_holes(a > 0.5).astype(np.float32))
# Edge pixels take the colour of the nearest solid pixel a few pixels in: the rendered rim picks up green
# bounce light, so it is skipped. Alpha carries the anti-aliasing.
solid = nd.binary_erosion(a > 0.98, iterations=6)
# No body is green, so green above red and blue anywhere is spill from the key.
src[..., 1] = np.minimum(g, np.maximum(r, b))
_, (iy, ix) = nd.distance_transform_edt(~solid, return_indices=True)
rgb = src[iy, ix]
ys, xs = np.nonzero(a > 0.02)
y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
h, w = y1 - y0, x1 - x0
area = a.sum()
scale = min(0.96 * S / max(h, w), 0.8 * S / np.sqrt(area))
img = Image.fromarray((np.dstack([rgb, a])[y0:y1, x0:x1] * 255).round().astype(np.uint8), "RGBA")
nw, nh = max(1, round(w * scale)), max(1, round(h * scale))
img = img.resize((nw, nh), Image.LANCZOS)
out = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ox, oy = (S - nw) // 2, S - nh - round(S * 0.02)
out.paste(img, (ox, oy))
# Re-bleed after the resize so fully transparent pixels hold body colour (safe for any later scaling).
o = np.asarray(out).astype(np.float32) / 255
sol = o[..., 3] > 0.5
_, (iy, ix) = nd.distance_transform_edt(~sol, return_indices=True)
o[..., :3] = o[iy, ix, :3]
o[..., 3][o[..., 3] < 2 / 255] = 0
Image.fromarray((o * 255).round().astype(np.uint8), "RGBA").save(sys.argv[2], optimize=True)
dist = nd.distance_transform_edt(o[..., 3] > 0.5)
cy, cx = np.unravel_index(np.argmax(dist), dist.shape)
print(f"{cx / S:.3f} {cy / S:.3f} {dist.max() / S:.3f}")
```

다시 만든 뒤에는 `npx vitest run`(목록과 파일이 맞는지 확인)과 화면 스크린샷으로 밝은/어두운 줄, 대기 줄, 마우스 올린 줄 위에서 가장자리와 눈 위치를 본다.
