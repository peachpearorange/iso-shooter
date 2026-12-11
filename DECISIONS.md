# Decisions not specified by the design doc

One line each. Numbers live in `src/tuning.rs`, colours in `src/palette.rs`.

## Scope
- Built: Milestone 1, plus (on request) breakable crates, the bomb glove with ammo, a weapon wheel, touch controls, an Android build, generated stations and shuttle travel between locations.
- Still not built from the full doc: jump, ramps.
- No arenas (removed on request): enemies are placed in the level and act whenever you're on their floor and close enough. Nothing locks.

## Camera
- Camera target is exactly the player's position (no lag); "smooth" comes from sub-texel offsetting only.
- Fixed zoom: 32 low-res texels per world unit (1 tile = 1 unit).
- Rotation tween is linear over 0.2 s; Q rotates one way, E the other.
- Movement uses the camera's current yaw, including mid-tween.

## Rendering
- Light direction is fixed in the world and does not rotate with the camera.
- No outlines (removed on request; overrides pipeline step 6 and "outlined" in step 9).
- AO is baked by casting 16 hemisphere rays per vertex against the mesh's own triangles (range 0.5) and only darkens by up to 25%. The bake is split across the CPU's threads; the cut-down copy of each floor reuses the full floor's values for every vertex both share (only the cut tops are baked again); a crate is baked against just the floor triangles within reach of it.
- AO is applied after the light bands as a faint multiplier, so it never pushes a surface into a darker band.
- Character AO is baked per part (a part only occludes itself), not across the whole posed character.
- Crates are baked against the static geometry around them, which is baked without them, so a broken crate leaves no dark patch.
- Every face has a material: a palette colour plus a pattern that the shader turns into texture from world position. No 2D textures are authored.
- Patterns: paint = rare light/dark blotches; panel = paint + a seam every tile; metal = horizontal streaks; deck = 1x1 plates with seams, corner rivets and per-plate tone; wood = 0.2-wide planks with gaps, per-board tone and stretched grain; screen = scanlines, unlit.
- Pattern features are at least one low-res texel, and patterns are quantised into a few tones so they read as pixel art.
- Characters, projectiles, pickups and pads stay flat (no pattern).
- Space (background and window panes) shows a starfield fixed to the screen, drawn in the upscale pass so it never crawls; 0.6% of space pixels are stars.
- Lower floors: 35% darker and 50% greyer per floor of depth; only static geometry and crates are drawn there.
- Palette values are treated as final display colours; lighting maths is done on them directly (no linear-space conversion).
- The HUD is a separate low-res layer composited in the upscale pass, so it is not shifted by the sub-texel offset.
- Window opens at 1440x810 (3x). The scale is the largest whole number that still shows 480x270; the low-res image then grows (in even sizes) to cover the whole window, so wider or taller screens see more of the station instead of black bars. Touch buttons stay anchored to the edges.
- Android hides the status bar (window FULLSCREEN flag); the navigation bar is left as the system shows it.
- Per-draw data goes in an instance vertex buffer (not a storage buffer) so it works on mobile GPUs.
- Backface culling is off.
- The dev profile builds with opt-level 1, because unoptimised mesh generation took ~5 s at startup.

## Station
- Floors are 3 units apart; floor slabs are 0.3 thick.
- The floor you're on has its walls cut at 1.5 high; floors below you have walls running up to the slab of the floor above, so the stack has no gap.
- Tile chars in RON: `.` floor, `#` wall, `=` grate, space = void/shaft.
- A grate is 3 bars per tile running along x, with gaps showing the floor below.
- Walls are built by tracing the outline of the wall tiles and sweeping cross-section profiles along it.
- Ribs (metal, standing 0.1 proud) go at every corner and every 3 tiles along straight runs, aligned to world coordinates.
- Each bay between two ribs takes a style from a hash of where it starts: panel, overlapping plates, louvred vent, or panel with two pipes.
- A bay facing into the station with space directly behind its one-tile wall becomes a window 35% of the time: sill, glass pane onto space, lintel.
- Where two different profiles meet in a straight line, the bulkier one is the envelope and the step face is filled from the other out to it.
- Elevator and checkpoint pads are coloured squares in the floor mesh.

## Props
- Placed by a seeded rule, not by hand: floor tiles touching a wall, 60% chance in corners, 12% along walls.
- Never near drop edges or grates, under a shaft, within 1.6 of a spawn or pad, or where they would split a walkable area in two.
- Kinds by weight depend on the room's theme (table in tuning.rs); outside rooms (the hand-made station): crate stacks 40%, barrel groups 20%, gas tanks 12%, terminals 12%, machinery 16%. Storage, Engineering and Hydroponics rooms also put a few props on open floor away from walls.
- Crate stacks are 1-3 high, taller where more walls surround the tile; each crate is smaller and twisted a little.
- All props are swept profiles: crates (frame bands, recessed planks, corner boards), barrels (hoops, recessed lid), tanks (foot ring, band, dome), terminals (plinth flaring to a desk, screen on top), machinery (louvred sides, corner posts), lockers (door panels with vent slits, top lip), planters (trough with soil and a few hashed green leaf blobs).
- Every prop blocks movement and shots for its whole tile.
- Crates break all at once when dashed into, from one player blaster shot, or from a blast within range; enemy shots don't break them.
- A broken crate drops 4 bolts, or (50%) an ammo pickup for a random weapon.

## Player
- Forward of every model is +z; on desktop facing follows the cursor projected onto the plane of the player's feet.
- Dash goes in the move direction (or facing if standing still) for 0.15 s at 16 u/s, invulnerable throughout, 0.6 s cooldown; no dash while falling.
- Damage is 1 pip per hit with no invulnerability after being hit (only dash gives it).
- Walking onto any void tile starts a fall; controls are locked only while airborne, and the player falls straight down.
- The current floor is the one whose surface is at or below the player's feet.
- Elevators are instant: stepping onto a pad moves you to the paired pad; you must step off before it works again.
- Checkpoint is set by standing on a checkpoint pad; death or falling 10 units below the bottom floor respawns there at full health. Killed enemies and broken crates stay that way.

## Weapons
- Blaster: hold to fire, 1 shot every 0.12 s, 18 u/s, 14 unit range, 1 damage. Ammo starts 60, max 120, +30 per pickup.
- Bomb glove: one bomb every 0.7 s, lobbed in an arc 1.5 high to the aim point (at most 8 away) at 9 u/s; it flies over walls and explodes on landing.
- Explosion: radius 1.8, 3 damage to enemies, breaks crates, doesn't hurt the player; shown as a bright sphere growing over 0.2 s. Ammo starts 5, max 10, +3 per pickup.
- No wrench: the dash is the melee attack. While dashing, crates within 0.15 of the player's edge break, and each enemy that close takes 2 damage once per dash (the player can't be hurt mid-dash).
- Projectile hits are tested on the floor plane (x, z) only, ignoring height.
- Ammo pickups are collected on touch (no magnet); bolts magnet within 2.5 units.

## Weapon wheel
- Opens with Tab (held) on desktop or the WPN button on touch; the game is paused while it is open.
- Weapons sit around the screen centre; the one in the direction of the pointer (mouse, or the newest touch) is highlighted.
- Desktop: releasing Tab picks it. Touch: lifting a finger that touched down after the wheel opened picks it.
- The wheel replaces the doc's 1/2 keys and mouse-wheel switching.

## Touch controls
- On-screen controls appear once the first touch arrives.
- Left half: floating move stick (origin where the thumb lands); speed rises linearly with thumb distance, full at the stick edge.
- Right half: floating aim stick; facing follows it, and once the thumb reaches the stick's edge (50 low-res px) the weapon fires at its normal rate.
- A stick-aimed bomb lands 5 units away in the aim direction.
- Buttons (40 low-res px squares, labels drawn at 2x): `<` and `>` rotate the camera (top centre); WPN at the top right; DASH at the bottom right. Right-edge controls (and the bolt counter, on touch) sit 40 low-res px in from the edge to clear the Android navigation bar.
- Weapon name and ammo are drawn at 2x.

## Enemies
- Sight: an enemy sees the player when on the same floor, within 12 units, the player isn't airborne, and a straight line between them (sampled every quarter tile) crosses no wall, prop or shuttle.
- While it sees the player it chases and attacks as before. Out of sight it walks (drones fly) to where it last saw or heard the player, without attacking, and gives up after 5 s or on getting there; then it stands still.
- Noise: firing the blaster or throwing a bomb alerts enemies on the same floor within 9 units, through walls; an explosion alerts within 14. Alerted enemies head for where the noise came from. Footsteps and dashing are silent.
- Enemies move straight at or away from the player (no pathfinding) and treat void tiles as walls; they don't push each other apart.
- Charger: 4 HP, 4 u/s; inside 1.3 units it stops, winds up for 0.5 s (leans back, raises arms), hits if the player is within 1.6, then recovers for 0.6 s.
- Drone: 3 HP, hovers 1.3 above the floor, keeps between 5 and 7 units away, fires a 5 u/s shot every 1.6 s.
- Each enemy drops 3 bolts in a small ring; bolts never despawn.

## Animation
- All poses use one global 12 fps stepped clock; swing and wind-up progress are stepped the same way.

## Android
- Packaged with `cargo apk` (settings in `Cargo.toml`), arm64 only, min SDK 26, landscape.
- The hand-made level is compiled into the binary and the others are generated, so no asset loading is needed on the phone.
- The GPU surface is rebuilt each time the app resumes.
- CI signs the release APK with one keystore stored in repository secrets (`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`), so every build installs over the last.

## Feedback visuals
- Move mark: a flat bar on the floor from the player's edge in the walk direction, length 0.6 × stick amount; orange while partial, green at full speed (desktop keys are always full).
- Aim line: a thin bar from the weapon hand along the facing, length 2 × aim-stick amount; white, red while firing (thumb at the edge, or LMB held). Desktop always shows it at full length.
- Hit flash: a player or enemy taking damage is drawn pure white for 0.1 s (shader mix to white).
- Crate break: 8 wood cubes (0.22) fly out and up, land on the floor and vanish after 0.6 s.

## World and shuttles
- Three locations linked in a ring by shuttles: two generated stations (seed 1: 64x52, 3 floors; seed 7: 76x44, 2 floors), then the original hand-made station (given a shuttle in its hall). Each shuttle flies to the next; the game starts in the first.
- A location is built the first time you arrive (a pause of a couple of seconds) and kept as you left it: killed enemies and broken crates stay. Health, bolts, weapon and ammo travel with you.
- Shuttle: 3x5 tiles, solid, nose to -z, swept hull (skids, orange stripe, dark window band, sloped roof) with a fin, two engines and a rear ramp that hinges down from the hatch.
- Boarding: walk up the ramp into the middle of the rear tile. The player disappears inside and the ramp swings shut over 0.6 s; the next location then loads (the first visit pauses here).
- Flight: 3 s of the shuttle alone in space, nose toward screen right at the current camera angle, bobbing 0.06 up and down once a second, while the stars scroll left 160 low-res px/s in whole pixels. Input is ignored.
- Arrival: the destination shuttle's ramp opens over 0.6 s, then you appear in its rear tile and walk out; the spot two tiles behind the ramp becomes your checkpoint. Its ramp won't take you back until you've stepped off the boarding tile once.

## Station generator
- Each floor's area is split in two along its longer side (cut at least 8 from each end) until no part is longer than 16; each part gets a room inset 1-2 tiles; the two closest rooms across every split are joined by a 2-wide L corridor, so each floor is connected.
- Upper floors use a smaller area (18% per side per floor up). Every empty tile touching floor becomes wall, so gaps between rooms show space through windows.
- The hangar is the biggest ground-floor room the shuttle fits (with space round it); the shuttle sits near its north wall.
- Between each floor and the next: 2 elevator pairs in random rooms. An upper room has a 35% chance of a 2x2 drop shaft where the floor below is open.
- Checkpoints: the arrival point, plus a pad in 20% of rooms. Enemies: about one per 45 room tiles, 40% drones, none within 9 of the arrival point.
- Room themes (other than the hangar): Storage 30%, Engineering 25%, Control 15%, Quarters 15%, Hydroponics 15%.
