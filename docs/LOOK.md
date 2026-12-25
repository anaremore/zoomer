# How Zoomer looks

A printed poster that moves: flat colors, hard light, dark ink lines, dots in the shade, a painted sky.
Read this before you add or change anything that is drawn in the world.

## Rules

- **One material.** Build shapes with `art::Shape` and draw them with `Look::ink`. Light, ink lines, dots, haze and
  rain then come by themselves. A material of your own has none of them and looks like it is from another game.
- **Say what it is made of** with `art::Surface` (paint, glass, leaves, wet...). Don't copy an effect into a new shader.
- **Ink lines come from depth**, not from color. A step in the shape gets a line; two colors side by side don't. So
  give things real edges where a line should be, and don't model outlines or paint them on. Many thin steps close
  together turn into a black smudge: keep small parts few and thick.
- **Round things need round light.** Few faces are fine, but bend their normals (`Shape::bend`) or use `lathe`.
  Trees and bushes are `Surface::Leaves`.
- **No large empty ground.** Pieces of a course and the road get patches, grit, tufts and ripples through
  `Shape::as_ground`, by their color. Only for what never moves: the marks belong to a place in the world.
- **Marks are quiet, and fade before they get too small.** Whatever flickers at speed is worse than nothing.
- **Readable first.** The road, its lines, traffic and the ball stand out from everything else, at 200 km/h too.
- **One star per view.** If everything is special, nothing is. A sign may shout if it is a landmark, a finish or the
  name of a place. Its neighbors stay calm: a good name, one idea, two or three colors.
- **A course keeps its calm.** Open road, plain rock and sky are part of the look, not gaps to fill. One landmark at a
  time, with quiet in between, and few colors. A new look makes a course clearer, never just fuller: someone who
  knows it from before must know it again at once.
- **A sign has one idea**, seen in a second. One picture or one joke in the word, not both, and no second line, ribbon,
  lamps or sparkles unless they do a job. If it is as good without a part, leave the part out.
- **A drawing is not the thing.** Outlines, highlights and shadows of a drawn logo become steps, depth and the game's
  own light. A sign that looks like a sticker is not done.
- **No** photo textures, realistic materials, bloom or temporal anti-aliasing. No real brands.

## Before it is done

- Compare the same view before and after, with `--postcards`: by day, at night, from behind the car and up close.
  If it isn't clearly better, leave it out.
- Measure the same drive before and after (`--along --steady --race`). More than about 5% of a frame needs to be
  off in the lighter picture (`Settings::lighter`). Some players have a laptop without a graphics card of its own.
- Draw in the set `clips::Cast`, or clips will not have it.
