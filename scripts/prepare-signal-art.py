"""Build the runtime graphics from the supplied SIGNAL_MINES pack (Pillow required)."""
from pathlib import Path
import sys
from PIL import Image

source = Path(sys.argv[1])
out = Path(__file__).resolve().parents[1] / 'apps/web/public/art/signal-mines'
out.mkdir(parents=True, exist_ok=True)

# Normalize meaningful alpha bounds on a shared transparent square.
def sprite(relative, size, name=None):
    original = Image.open(source / 'assets' / relative).convert('RGBA')
    box = original.getchannel('A').point(lambda value: 255 if value > 64 else 0).getbbox()
    if not box:
        raise ValueError(relative)
    cropped = original.crop(box)
    inner = size - 4
    cropped.thumbnail((inner, inner), Image.Resampling.LANCZOS)
    target = Image.new('RGBA', (size, size))
    target.paste(cropped, ((size - cropped.width) // 2, (size - cropped.height) // 2))
    target.save(out / f'{name or Path(relative).stem}.webp', lossless=True, method=6)

for name in ('tile-closed', 'tile-open', 'tile-selected', 'tile-jammed'):
    sprite(f'tiles/{name}.png', 192)
sprite('flags/flag-yellow.png', 144)
sprite('mines/mine.png', 144)
for name in ('icon-attack', 'icon-reflect', 'icon-scan'):
    sprite(f'icons/{name}.png', 96)
for name in ('avatar-guardian', 'avatar-scout', 'avatar-striker'):
    sprite(f'avatars/{name}.png', 128)
for name in ('mascot-default', 'mascot-happy', 'mascot-sad'):
    sprite(f'mascot/{name}.png', 256)

for kind in ('attack', 'reflect', 'explosion'):
    strip = Image.new('RGBA', (160 * 6, 160))
    for number in range(1, 7):
        frame = Image.open(source / 'animations/frames' / kind / f'{number:02}.png').convert('RGBA')
        if frame.size != (512, 512):
            raise ValueError((kind, number, frame.size))
        strip.paste(frame.resize((160, 160), Image.Resampling.LANCZOS), ((number - 1) * 160, 0))
    strip.save(out / f'fx-{kind}.webp', quality=88, method=6)

for relative, name, maximum in (
    ('concept_art/signal-mines-key-art.png', 'key-art', 1200),
    ('assets/backgrounds/lobby.png', 'lobby', 1000),
    ('assets/backgrounds/arena.png', 'arena', 1200),
    ('assets/results/victory.png', 'victory', 1000),
    ('assets/results/defeat.png', 'defeat', 1000),
):
    original = Image.open(source / relative).convert('RGB')
    original.thumbnail((maximum, maximum), Image.Resampling.LANCZOS)
    original.save(out / f'{name}.webp', quality=85, method=6)
