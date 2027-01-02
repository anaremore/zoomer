# How Zoomer looks

A printed poster that moves: flat colors, hard light, dark ink lines, dots in the shade, a painted sky.
Read this before you add or change anything that is drawn in the world. Words on the glass are in [SCREEN.md](SCREEN.md).

## How it is drawn

- **One material.** Build shapes with `art::Shape` and draw them with `Look::ink`. Light, ink lines, dots, haze and
  rain then come by themselves. A material of your own has none of them and looks like it is from another game.
  The boost flame is the exception (`flame.rs`): it is light itself, and the graphics card bends it.
- **Say what it is made of** with `art::Surface` (paint, glass, leaves, wet...). Don't copy an effect into a new shader.
- **Ink lines come from depth**, not from color. Give things real edges where a line should be, and don't model outlines
  or paint them on. Many thin steps close together turn into a black smudge: keep small parts few and thick.
- **Round things need round light.** Few faces are fine, but bend their normals (`Shape::bend`) or use `lathe`.
  Trees and bushes are `Surface::Leaves`, in two or three steps of one color.
- **No large empty ground.** Pieces of a course and the road get patches, grit, tufts and ripples through
  `Shape::as_ground`, by their color. Only for what never moves: the marks belong to a place in the world.
- **Marks are quiet, and fade before they get too small.** Whatever flickers at speed is worse than nothing.
- **Shade has a color**: the thing's own, times a cool violet or blue. Never black or gray.
- **Nothing shines back from the street.** No neon, lamp or sign is mirrored in asphalt, on any map, in the rain neither.
  Wet ground is only darker. Light on the ground is a pool with an edge.
- **No** photo textures, realistic materials, bloom or temporal anti-aliasing.

## Color and light

- **Hot pink `0xFF1E8C` is the ball's, pure red `0xF0202A` is for tail lights.** Scenery and things for sale have neither.
  Pink is also a player's color and the tip of a boost flame. The softer rose `0xFF4F78` is for
  Top Dollah alone, also in the casino.
- **Colors that players mix keep to the same rules**, in `protocol/src/dye.rs`, which the server goes by too: none darker than a night blue or
  lighter than cream, none stronger than the ready-made paints, and around the red and the pink there is cherry and raspberry
  instead. They are plain paint. Whatever shines, moves or was earned, such as the trophy gold, stays an item of its own.
- **A place has one hour and one family of colors.** New colors are steps of those it has. Bright ones are for cars, danger
  and the one star. Light changes only where the course is a journey (Final Approach, Movie Studio, Cut Up), and then out of
  sight: in a tunnel, hall or hangar. At Putt Palace it goes slowly, from hole to hole.

| Place | Hour | Colors |
|---|---|---|
| Long Drive | evening | orange to mauve sky, purple asphalt, dark pines, straw, brick |
| Coast Bends | early morning | cream and blue sky, white, cobalt, lemon |
| Beach Boulevard | noon | blue, turquoise water, pale sand, pastels |
| Quarry Drop | summer morning | warm sand from `0xCB8450` to `0xF4EDDB`, orange and cream barriers |
| Downhill | mountain morning | fresh green, snow, orange, blue, cream. Little fog, unless a twist brings it |
| Rough Side | clear night | indigo, sodium lamps `0xFFB65C`, mint |
| Midnight Spiral | the same night | cooler indigo, cyan in the city, amber and orange maples in the mountains |
| Final Approach | sunrise | navy, yellow, white, orange barriers on the runway |
| Fairway Mall | late evening | orange under violet |
| The Lucky Lie | desert dusk | teal over apricot. Inside dark aubergine, teal, red, brass |
| Putt Palace | noon at hole 1, night at hole 9 | felt green, cream, lemon, aqua, tangerine, timber |
| Cut Up | sunset, night, clear day, late afternoon | as Long Drive on the coast, indigo and mixed neon in the city, red rock and dust in the canyon. Three laps are courses of ours and keep their colors: Midnight Spiral's mountain, Beach Boulevard, and Rough Side under a low yellow sun, mauve where it does not reach |
| Movie Studio | afternoon on the avenue, then each film its own | see `light` in `studio/mod.rs`: hot dust, black and gray, swamp green, pale ice blue, teal storm, violet night |
| Bunker Hill | late summer afternoon | red clay, mown green, cream, bottle green. The flag alone is yellow |
| Divot Downs | Saturday night under floodlights | dark brown dirt, lit lawn, cream, petrol blue. Yellow for the roof of the stand. Around the pool of light all is blue |

A new course takes an hour and a family that are not in this table, and adds its row.

- **The road's own lines are its lightest edge.** Long plain walls along it are a step darker. Striped barriers may have cream,
  and Beach Boulevard keeps its white walls. In the middle, two yellow lines mean that traffic comes at you, two pale lines
  7.4 m apart that the middle has no traffic.
- **In a room walls and ceiling are quieter than what people come for**, the floor is quietest. Rooms are
  dark, with pools of light on what people come for, never evenly bright. A diner may be a little friendlier than a casino.

## What stands there

- **Readable first.** Road, lines, traffic, your car and the ball stand out, at 200 km/h and in a picture 300 pixels wide.
- **One star per view.** If everything is special, nothing is. One knows it by its outline, without words. Nothing is built in
  front of it. On open road no second star follows for about 150 m. In a street, figures on the roofs are part of the row.
- **A star beside a road is as big as a house**, dead ahead at the end of a straight or outside the next bend.
  Many things of 3 to 8 m, spread evenly, are confetti.
- **A course keeps its calm.** Open road, plain rock and sky are part of the look, not gaps to fill. A new look makes a course
  clearer, never just fuller: someone who knows it from before must know it again at once. In a finished place, a new
  idea replaces an old one.
- **A sign has one idea**, seen in a second, in two or three colors: one picture or one joke in the word. Both only if the
  picture plays the name, as the digger does that lifts the N of BUNKER BUSTER. No ribbon, lamps or sparkles without a job.
- **What one drives past has one line.** A second joke is for where people stand and read. A second line may help the driver:
  JUMP 2 OF 7: 48 M. Signs from 0.2.0 keep theirs. No sign says what one can see: the joke is in the thing itself.
- **Where one has to slow down for a bend, a row of dark boards with two yellow arrows stands on its outside** (`signs::bend`),
  about 2.7 x 2 m, seen from 120 m. They look the same on every course, as a warning is known without thinking. A street
  whose bends one can see doesn't need them.
- **Only a landmark, a finish or the name of a place may shout**, with bulbs and rays too. Its neighbors are calm boards.
- **Letters are flat on their board.** Thick ones with real depth are for THE BUNKER, the
  machines of the casino, and the names of Fairway Mall and The Lucky Lie.
  Shops may have letters cut out of a sheet instead: a hand before the wall, at most 0.10 thick, flat in front, no slanted edges.
- **No real brands, people or cars** on anything.
- **A drawing is not the thing.** Outlines, highlights and shadows of a drawn logo become steps, depth and the game's
  own light. A star sign that looks like a sticker is not done. A machine one stands before has a body of its own.
- **Things touch what they touch.** Feet, wheels, hands and curtains meet what they rest on, and nothing clips.

What must be done before it is done is in [DONE.md](DONE.md).
