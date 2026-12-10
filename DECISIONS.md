# Decisions not specified by the design doc

One line each. Numbers live in `src/tuning.rs`, colours in `src/palette.rs`.

## Scope
- Built Milestone 1 only: no jump, bomb glove, weapon switching, ammo, crates or ramps yet (none are in the M1 list).
- With no crates in M1 there is no ammo source, so the blaster has unlimited ammo and the HUD shows no ammo count.
- Kept from the full doc because M1 enemies need them: 5-pip health, respawn at checkpoint, bolt drops with magnet, HUD (pips, weapon name, bolts).

## Camera
- Camera target is exactly the player's position (no lag); "smooth" comes from sub-texel offsetting only.
- Fixed zoom: 20 low-res texels per world unit (1 tile = 1 unit).
- Rotation tween is linear over 0.2 s; Q rotates one way, E the other.
- WASD uses the camera's current yaw, including mid-tween.

## Rendering
- Light direction is fixed in the world and does not rotate with the camera.
- AO multiplies the light before banding, so AO only shows when it pushes a surface into a darker band (keeps everything in 3 hard bands).
- AO is baked by casting 16 hemisphere rays per vertex against the boxes of the mesh's other primitives (range 0.8, strength 0.6).
- Character AO is baked per part (a part only occludes itself), not across the whole posed character.
- Outlines: a texel is outlined if a neighbour is farther by > 0.25 units (nearer side only, keeps lines 1 texel) or if its right/down neighbour's normal differs (dot < 0.8).
- One outline colour for everything (palette OUTLINE), including lower floors.
- Lower floors: 35% darker and 50% greyer per floor of depth; projectiles, pickups and shadows are never tinted (they only exist on the current floor).
- Only static geometry is drawn for lower floors; entities on other floors are not drawn.
- Palette values are treated as final display colours; lighting maths is done on them directly (no linear-space conversion).
- The HUD is a separate 480x270 layer composited in the upscale pass, so it is not shifted by the sub-texel offset and doesn't jitter.
- Window opens at 1440x810 (3x); the remainder of any window size is letterboxed in black.
- Backface culling is off.

## Station
- Floors are 3 units apart; walls are 1.5 high; floor slabs 0.3 thick.
- Tile chars in RON: `.` floor, `#` wall, `=` grate, space = void/shaft.
- A grate is 3 bars per tile running along x, with gaps showing the floor below.
- Arena doors are tile coordinates in the level data: invisible and open until the arena starts, solid red blocks while locked.
- Elevator and checkpoint pads are coloured squares baked into the floor mesh.

## Player
- Forward of every model is +z; facing follows the cursor projected onto the plane of the player's feet.
- Dash goes in the move direction (or facing if standing still) for 0.15 s at 16 u/s, invulnerable throughout, 0.6 s cooldown; no dash while falling.
- Damage is 1 pip per hit with no invulnerability after being hit (only dash gives it).
- Walking onto any void tile starts a fall; controls are locked only while airborne, and the player falls straight down.
- The current floor is the one whose surface is at or below the player's feet.
- Elevators are instant: stepping onto a pad moves you to the paired pad; you must step off before it works again.
- Checkpoint is set by standing on a checkpoint pad; death or falling 10 units below the bottom floor respawns there at full health.

## Weapons
- Blaster: hold LMB, 1 shot every 0.12 s, 18 u/s, 14 unit range, 1 damage.
- Wrench: RMB, hits once at swing start in a 120 degree arc out to 1.4 units, 2 damage, 0.35 s per swing.
- Projectile hits are tested on the floor plane (x, z) only, ignoring height.

## Enemies
- Perception: same floor and within 12 units; no line-of-sight test.
- Enemies move straight at or away from the player (no pathfinding) and treat void tiles as walls; they don't push each other apart.
- Charger: 4 HP, 4 u/s; inside 1.3 units it stops, winds up for 0.5 s (leans back, raises arms), hits if the player is within 1.6, then recovers for 0.6 s.
- Drone: 3 HP, hovers 1.3 above the floor, keeps between 5 and 7 units away, fires a 5 u/s shot every 1.6 s.
- Each enemy drops 3 bolts in a small ring; bolts never despawn, magnet within 2.5 units.

## Arenas
- An arena starts when the player's centre is inside its zone rectangle while standing (not falling).
- Each wave spawns all at once as soon as the previous wave is dead.
- Dying in an unfinished arena resets it: its enemies are removed and the doors open.

## Animation
- All poses use one global 12 fps stepped clock; swing and wind-up progress are stepped the same way.
