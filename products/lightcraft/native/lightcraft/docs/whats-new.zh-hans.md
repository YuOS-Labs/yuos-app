# LightCraft 新功能

## 未发布

### The Before view no longer shows your edits while it renders
- Switching to an edited photo with Before showing (the Before view, Side by Side, Top/Bottom and both wipes) no longer shows the edited photo on the Before side until the Before render arrives. Only a thumbnail rendered from the photo as it is, while that is its Before state, stands in for it; otherwise the Before side says it is rendering, or shows why its render failed and how to try again (Reload from Disk, or Locate Missing File when the original is offline). In the wipes the edited view stays on its side of the line (issue #2248).

### Library files are never read or locked through a link
- Opening or checking a library no longer reads or locks a file through a symbolic link at a catalog file's name (issues #2552, #2122). Links at `catalog.snap`, `catalog.log` and the settings files such as `prefs.json` are no longer read, so a private file can't be copied into the library as a damaged settings file, and a link at `catalog.lock` is no longer locked or, when dangling, created. Appending to `catalog.log` and cutting it back, which already refused a link, now also refuse one put there while the file is being opened. A link, or anything else that isn't a regular file, at a catalog file's name keeps the library from opening, with a message naming it, until it is removed. At a settings file's name it is left alone: the defaults are used with a warning, and that file isn't overwritten until the link is removed. At `catalog.lock` the library still opens, but without its lock, so a second program could open it too until the entry is removed; a warning names the file and says to remove it. A hard link is a regular file and is used as before.

### Preset groups of your own
- ⋯ → New Group… makes a group without moving a preset: it stays listed while empty, and is saved with the library.
- A group of your own has Rename… and Delete Group… on its header. A group with built-in presets offers neither.
- Add to Favorites on any group's header, built-in ones included, stars it and lists it above the other groups.

### Exposure no longer burns out JPEGs (process 22)
- Raising Exposure on a JPEG, PNG or TIFF used to turn every tone it lifted past white flat white, so a small move could ruin the highlights. It now brightens the shadows and midtones by the full amount and eases the highlights towards white, keeping their detail. Raws and darkening are unchanged. This is rendering process 22: photos you already edited keep their look until you choose Photo ▸ Update to Current Process.

### Quieter date headings in the photo grid
- With Group by Date set to Automatic, days with only one or two photos that sit next to each other in the same month now share one heading instead of each getting their own, such as "September 2026" or "September 2026, 1–18". Days with more photos keep their own heading, and choosing Day, Month or Year yourself works as before.

### `library.groups` follows the grid in Recently Added and Recently Deleted
- In Recently Added the command now returns import-date headings, as the grid shows, and in Recently Deleted it returns none (issue #5926).

### Canon RF 24–240mm lens profile corrections at 24 mm
- A raw taken at 24 mm with the Canon RF24-240mm F4-6.3 IS USM could show "No lens profile found" even with the matching lens database installed, because the distortion and the shading did not fit the correction's error limits at f/4 and f/8. The distortion fit now tries a second fit weighted toward the largest errors (the same fit for all three colour planes), and strong shading that a gain curve cannot follow is kept as the measured attenuation instead. LightCraft retries missed profiles when the original is available. If an automatic profile has only distortion or only shading and the database offers both, it also checks for the missing correction (part of #329).
- Catalog format 20 stores strong lens shading as attenuation. Older versions can no longer open a library after it has been upgraded to format 20. If LightCraft cannot make the backup, it defers the upgrade and older versions can still open the unchanged library. While the upgrade is deferred, strong shading found automatically waits for it, so the library stays readable by the previous version as far as lens shading goes.

### Highlights adapts to each photo's tonal range (process 18)
- Highlights now adapts to the photo: on a photo with a wide range from its darkest to its brightest tones it recovers more and reaches further into the upper midtones, and on a flat photo it acts more gently. A zoomed-in view, a preview and an export of the same photo get the same result. A black border or backdrop no longer makes it overreach.
- Shadows takes its full amount again: process 13 eased it off at large amounts, which on process 18's Lightroom base curve left Shadows +50 and +100 too weak.
- This is part of rendering process 18: photos you already edited keep their look until you choose Photo ▸ Update to Current Process. See [Highlights relative to the frame's range](hs-range.md).

### A default base curve for camera profiles without one (process 18)
- A raw developed with an imported camera profile that has no tone curve of its own, such as Adobe Standard, now gets a default base tone curve, applied hue preserving, instead of the tone of the camera's JPEG. Panasonic Lumix S9, S5, S5 II and S5 IIX raws (RW2) have a measured exposure offset; other cameras get the same curve without one, so they can come out a little lighter or darker. This is part of rendering process 18: photos you already edited keep their look until you choose Photo ▸ Update to Current Process. See [The default base curve](default-tone.md).

### Colour Grading wheels reach different tones and spare colours already leaning their way (process 18)
- The colour grading wheels now tint with a strength and direction that depend on the wheel's hue, reach different tones (the shadows wheel spares the deepest blacks and reaches into the midtones, the global wheel acts most on the midtones), and give less tint to colours that already lean its way, so a warm grade no longer oversaturates warm colours. Blending, Balance and Luminance change with them. This is part of rendering process 18: photos you already edited keep their look until you choose Photo ▸ Update to Current Process. See [Colour Grading](grading-stage.md).

### Colour mixer bands in new places, stronger at large amounts (process 18)
- Each band of the colour mixer now covers different colours (a red-orange such as skin answers to Orange, Blue reaches further towards aqua and purple), and Hue, Saturation and Luminance act more strongly at large amounts than at small ones. The mixer now works before Whites, as in Lightroom, where it used to come after it. This is part of rendering process 18: photos you already edited keep their look until you choose Photo ▸ Update to Current Process. See [The colour mixer](mixer-stage.md).

### Convert Negative
- Photo ▸ Convert Negative renders a scan of a film negative as a positive, with a Simple and an Advanced panel, film presets, film base and gray point selectors, and a choice of whether the measurement balances the scene to grey or keeps its colour. The conversion is part of the photo's edit, so it can be copied to the other frames of a roll, synced, saved in a preset and undone. See [Convert Negative](convert-negative.md).
- Convert Negative acts on the selection: every selected frame that is not yet converted, shown and measured is converted and measured on its own scan, in one undo step, and the app says how many frames could not be measured. A frame already converted, shown and measured is left as it is.
- Copy Settings, Sync and Create Preset list **Negative Measurement** apart from **Convert Negative**, both ticked by default. Pasting the conversion alone keeps each frame's own measurement and measures a frame that has none.
- **Measure Selection as a Roll** measures the selected frames together and gives every frame that gave pixels that one measurement (`develop.negativeRoll`).

### Close or group panels from their tool icons
- Right-click Presets or a tool icon to close its panel or move it into the other panel's tab group. Click the icon to reopen its panel at its saved place.

### Lightroom catalogs import into libraries on exFAT drives
- Importing a Lightroom catalog into a library on an exFAT or FAT drive (or a network share without hard links) no longer fails with "cannot atomically publish archive: Operation not supported": the recovery archive in the library's `Interop` folder is saved another way that still never replaces an existing archive. When the archive can't be saved at all, the import goes on and warns, naming the folder, as documented. An `Interop` folder that can't be written to at all (or is a link) is refused before any photo is imported, naming it, since the import index must be saved there; a failed import-index write now names the file instead of reporting "invalid parameters".

### A taller filmstrip
- Drag the filmstrip's top edge up to make it taller, with bigger thumbnails and easier-to-read stars, as in Lightroom; double-click the edge for the usual height. From the keyboard, Tab to the edge and use Up and Down, Home for the usual height and End for the tallest. LightCraft remembers the height (issue #4110).

## 0.23.0 (2026-12-13)

### The loupe stays smooth in a big library
- Opening the loupe and stepping through photos no longer freezes the window for seconds in a library of many photos (about 2.4 s at 100,000 photos). The filmstrip and the photos prepared ahead used to copy and search the whole view on every frame, and the first steps started the background preparation (Settings ▸ Performance), which planned every photo in view in one go. They now work on what the filmstrip shows, and the preparation plans a few hundred photos per frame (LRC-PERF-PREP). The "Preparing photos in the background" row shows while they are planned, with no count until the photos are planned and the build starts, and its ✕ stops the planning.

### Broader Whites and parametric curve, hue-preserving tone curves (process 18)
- Whites now reaches into the upper midtones, and the Highlights, Lights, Darks and Shadows regions of the parametric curve are broader, overlap and add up when several are set. A contrast curve no longer turns orange towards red: the point curve keeps colours' hue, and the red, green and blue curves act on their channel after it. This is rendering process 18: new photos (and Reset) get it, photos you already edited keep their look until you choose Photo ▸ Update to Current Process. See [Whites and the tone curves](curve-stage.md).

### Folders sits right under Albums
- The sidebar now lists Albums, Folders, Local, By Date and Keywords: the folders your photos were imported from come right after Albums, ahead of Local, which stays the way to browse any folder on this computer. A sidebar still in the previous usual order is moved once, the first time this version opens it, keeping what you hid or folded; one you arranged yourself is left as it is, and a Folders you drag back below Local stays there. Reset Sidebar Sections gives the new order.

### Zoom to 1600 %
- The detail view now zooms to 1600 % instead of stopping at 800 %: zoom in, pinch, the wheel, the bottom bar's zoom menu (which now offers 800 % and 1600 %) and `view.navigate` all reach it, so you can check single pixels (issue #2652).

### Untouched raws keep their camera's preview
- A raw you haven't edited that was imported before its camera's white balance moved to Kelvin shows the camera's preview again, as its thumbnail and as the loupe's first picture, instead of a render of the whole raw (issue #4259).
- A raw whose as-shot white balance LightCraft hasn't read from its file yet no longer counts as edited, and Reset Edits gives it a raw's sharpening, colour noise reduction and Remove Hot Pixels.

### The tool strip's buttons no longer overlap in a short window
- In a short window or at a large interface zoom, Keywords and Info on the right-hand tool strip were drawn over More and History & Activity, and More could disappear under the Keywords icon. When there isn't room for both groups, Keywords and Info now follow More and the strip scrolls, so every button stays whole and clickable (issue #4711).

### Synchronize Folder after resizing or removing a face box
- Resizing or removing a face box the detector found, or undoing that, no longer lets Synchronize Folder act on an older scan of the folder: what it does now matches what a fresh scan shows (issue #5160). A manual Detect Faces on a photo of the folder also makes the saved scan out of date, so Synchronize Folder scans the folder again; faces found in the background still leave it current.

### Show in File Manager selects the photos on Linux
- On Linux, **Show in File Manager** now selects the photo, or every selected photo, in a file manager that offers the freedesktop `FileManager1` service, instead of opening only its folder. Without that service the active photo's folder opens, as before; when the selected photos are in several folders, a message says how many of them that folder doesn't show.
- The window no longer freezes while the file manager starts or stays open: Show in File Manager, Help ▸ Open Log Folder and **Show in File Manager** on a sidebar folder now run in the background. A sidebar folder now opens itself, not the folder above it. When the folder opener fails within a moment of starting, an error says so; a failure after that is not reported (issue #4652, #4658).

### Setting for how face regions in files are drawn
- Settings ▸ Import has a new "Face regions in files are drawn on" choice. Some applications draw their face boxes on the photo as stored, before its orientation turns it, but don't say so in a way LightCraft can tell from the box size, so the faces landed beside the people on rotated photos. Choose "The photo as stored, before it is turned" to turn those boxes by the file's orientation; the default still tells from the region size. It applies to photos imported or read again with Read Metadata from File afterwards (`library.xmpPreferences` `regionFrame`, issue #4935).

### Export warns when {album} has no album
- A Subfolder with `{album}` is left empty while the library isn't showing an album, or when the album's name has nothing usable in a folder name. When `{album}` is all there is, the files go straight into the export folder (with Same folder as original photo, into each original's folder); with other parts (`deliveries/{album}`) the rest of the subfolder still applies. The Export dialog now says so under the field, Export with Previous and Export with Preset say so when the export ends, and `app.export` returns a `warning` (issue #5182).

### Apple ProRAW no longer opens far too dark
- Apple ProRAW photos you add now start with Profile ▸ Camera local tone mapping on, so they open looking as the iPhone shows them. Apple's tone curve in these files is made to work together with the camera's local tone map; with the map off, the curve alone closed the shadows and midtones, and recent iPhones' ProRAW (JPEG XL compressed) opened about 1.5 stops too dark. Lightroom's default look for ProRAW applies the map as well. Photos already in your library keep their settings: turn the option on in the Profile panel.

### Gradients go where you drag
- Picking Linear or Radial with the pointer, under Create New Mask or in a mask's Add, Subtract and Intersect menus, no longer drops a gradient at a fixed spot (issue #2311). You drag on the photo, as in Lightroom: a linear gradient runs from the press to the release, a radial one is centred on the press. ⇧ keeps a linear gradient horizontal or vertical and makes a radial one a circle, and ⌥ (Alt) draws a linear one out both ways or a radial one from a corner. Esc puts the tool down, and one Undo removes the drawn gradient. By keyboard, and with L and R, a gradient is still placed at once.

### Rights metadata per export
- Exports from the command line, automation and saved presets can set the creator, copyright notice and status, usage terms and copyright URL written into the files, for a client delivery or a publication's credit, without changing the library (issue #5067). An Original export leaves the copied file's embedded metadata as it is and writes the override only to its XMP sidecar. The creator also feeds the `{creator}` file-name token, and a TIFF carries the override in its XMP only, not in the Artist and Copyright tags.

### A second 6, 7, 8 or 9 takes the colour label off
- Pressing a colour label key again takes the label off, as in Lightroom: 6 on a red photo clears its label. Photo ▸ Set Color Label does the same for the colour the photo has. With several photos selected, the active photo decides, as the Info panel's colour circles do. Shift+6 to Shift+9 still set the label and go on (issue #3081).

### Delete in Recently Deleted deletes permanently
- In Recently Deleted, the Delete key deletes the selected photos permanently, as Photo ▸ Delete Permanently does. It used to ask to move them to Recently Deleted, where they already were, and then do nothing. The files stay on disk, and Undo brings the photos back (issue #4425).

### Albums sort by capture date again
- An album sorted by Capture Date, with no filter on, listed its photos in the order they were added to the album, and descending only reversed that. It now lists them by capture date, as All Photos, folders and smart albums do (issues #4411 and #5143).

### AI agents in the open window
- While the open LightCraft window accepts agents, an AI app's plain `lightcraft-cli mcp` works in it by itself: no port, token or flag to configure. A window started with `--control PORT` keeps that port open for the whole run, and `lightcraft-cli mcp --connect PORT` reaches it as before. LightCraft Nightly takes no agents in its window this way. The new Settings ▸ AI Agents page shows the connection and sets the port, the folders the agent is told to use and what happens while LightCraft is closed (issue #5139).

### Local folders forget untouched raws again
- Raws you only browsed under Local with LightCraft 0.2.0 or older, and never changed, are forgotten again once their folder hasn't been browsed for the days set in Settings ▸ Performance ▸ Forget unchanged photos (issue #4255): since Remove Hot Pixels existed, each of them counted as changed and was kept. This is for raws whose white balance isn't shown in Kelvin; raws whose white balance is shown in Kelvin, DNGs among them, are still kept. Files and sidecars are never touched.

### No more flat grey in some unedited raws
- A raw whose camera JPEG is darker toward the frame's edges than in its middle could open posterised, before any edit: a white sheet filling the frame came out as a flat grey with contour bands, a dark ring around the subject and pale colours turned into orange blobs. On those frames the starting look learned the JPEG's darker edges as a tone curve that held over a stop of the scene at one grey. Such a curve is no longer used, and those frames start the way other photos whose camera JPEG can't be followed do: a partial look when it fits, else the camera's measured colour, or a neutral starting colour for a camera without one. The ILCE-7M3 frames that showed it now render smooth, though darker and cooler than their camera JPEG. Thumbnails and smart previews of affected raws are redrawn.

### Lens profiles are no longer looked up again at every start
- Opening a library ran "Looking up lens profiles" over the same raws every time, reading every file again (minutes on a large library on a network share), for photos it had already looked up (issue #3767). The quick check that picks the photos only asks whether the lens database knows the lens by name, while the lookup itself is stricter: a Nikon DSLR raw names only its lens's range ("50.0 mm f/1.8"), which matches some maker's profile by name, but its file gets only a profile named exactly by that range. Such a photo found nothing and was picked again at the next start. A lookup that found nothing is now remembered with the database it used, so the photo is read again only when the database changes (a download or update), when Enable Lens Corrections is ticked on it, when an agent asks for every photo (`library.refreshLensProfiles` with `all`), or when its file changed or was replaced (Reload from Disk, relinking, Find Missing Photos, Locate Folder, Convert to DNG).
- The catalog format is now version 16 (`Photo.lens_checked`, `Op::SetLensChecked`). Once this version has opened a library, older versions refuse it, as with every format change.

### Reload and Locate keep a photo's file facts current
- Reload from Disk and Locate Missing File now update what the catalog knows about a photo's file from the file itself: whether it is a raw or a rendered image, its file type, its lens data and the As Shot white balance. A raw replaced by a JPEG (or the other way round) no longer keeps the old type, and a photo whose camera was read wrongly at import edits white balance on the right scale. Your edits survive, a lens profile you chose is kept, and locating the same file at a new place keeps a camera or lens name you corrected. Undo restores the facts the photo had before.
- The catalog format is now version 18 (the file kind of a relink, the stored white balance scale). Once this version has opened a library, older versions refuse it, as with every format change.

### Renaming one photo of a pair no longer gives it the other's metadata
- When two photos in the library share a name apart from the extension (a raw and its JPEG, or `IMG_0001.jpg` and `IMG_0001.tif`), Rename Photos and Move to Folder now move the shared `IMG_0001.xmp` only with the photo it belongs to. A photo whose same-named sibling is not in the library still copies the shared sidecar, leaving the sibling's. Renaming or moving the other photo used to put a copy of that sidecar under its new name, and renaming the owner left a copy behind; either way one photo later read the other's rating, metadata and edits. Undo and redo do the same (issue #4713). Renaming a photo to a name whose shared sidecar another photo in the library comes first for (a raw of that name, or else the file whose name sorts first) keeps its edits under its own `<file>.xmp` name rather than in that photo's sidecar.

### macOS: the traffic lights are centred on the top bar
- The red, yellow and green window buttons now sit in the middle of the top bar's height, in line with its buttons and search field. Before, they kept macOS's own title-bar position and sat about 4 points higher. They stay centred when the window is resized, leaves full screen or changes appearance.

### Skip the update check at startup
- In Stable, turn off **Check for updates at start** under Settings ▸ General ▸ Startup. Use `--no-update-check` to skip it for one launch. **Help ▸ Check for Updates…** still checks on request.

### Filter for originals or virtual copies
- The filter bar has an Originals and copies menu next to Edited or not: Virtual copies shows only the virtual copies, Originals only the photos they were made from and the others, and it combines with the type and the other filters, so you can find the alternate edits of a shoot quickly (issue #5029).

### Filter for photos without a colour label
- The filter bar's Label group has a No label button after the colour swatches: on its own it shows the photos without a colour label, and with colours on it shows those photos too, so you can find what you haven't labelled yet while culling (issue #5028).

### Apple ProRAW tone chain fitted to Lightroom (process 17)
- On Apple ProRAW files with a profile tone curve, the Light sliders now run through a tone chain fitted to Lightroom Classic exports of an iPhone 12 Pro ProRAW, applying the profile curve to colour as well as brightness (issue #4195, #613). New photos (and Reset) get it; photos you already edited keep their look until Photo ▸ Update to Current Process.
- A source without the curve, including an older offline smart preview, keeps V16 rendering.

### File names sort by their numbers
- Sorting by File Name now reads the numbers in a name as numbers, so `IMG_2.jpg` comes before `IMG_10.jpg` instead of after it. Letters still ignore case. The import list, Recently Added and Auto-Stack use the same order (#4881).

### JPEG brackets merge in linear light
- Photo ▸ Photo Merge ▸ HDR… now works out the tone curve the camera applied to JPEG brackets, from the bracket itself, and undoes it before merging, so the frames agree more closely about each part of the scene. It needs the photos' exposure times and a bracket with a range of tones; when the curve can't be worked out, the bracket merges as before and the dialog says why. An HDR panorama's brackets share one curve (#4853).

### Brush Feather works on strokes (process 16)
- A brush stroke's edge now fades over the Feather you set. Overlapping dabs used to pile their soft edges up into an almost hard one: at Feather 100 and Flow 100, halfway out from a stroke's centre line was 90 % covered, and is now 50 %, as one dab is. Below Flow 100 a soft brush's centre builds up as a hard one's does, and Feather shapes only the edge. Auto Mask strokes, whose edge follows the photo's, are unchanged. New photos (and Reset) get it; photos you already edited keep their brushes until Photo ▸ Update to Current Process.

### Brush Flow as in Lightroom (process 15)
- Flow now builds up the way it does in Lightroom: one stroke at Flow 25 covers a little under half, at Flow 50 about three quarters, where it used to cover 90 % and more, and a slow stroke covers the same as a fast one (issue #4045). New photos (and Reset) get it; photos you already edited keep their brushes until Photo ▸ Update to Current Process.

### The White Balance Selector picks the spot you click on a corrected photo
- With lens or perspective correction on, the White Balance Selector read the photo's colour at another spot than the one under the pointer: the correction moves pixels, and the click wasn't moved back with them. Near the edges of a strongly corrected photo that was often the colour next to the one you clicked. It now samples the pixel you click.

### Lens profiles for compact cameras that name no lens
- Raws from compact cameras that record no lens name, such as the Canon PowerShot G7 X or the Sony RX100 II, now get their lens profile when the lens database has one for that camera (issue #3855). The lens is built in, so the camera tells which lens it is. Photos already in the library pick it up the next time the library is opened with the lens database installed, when the database is downloaded, or when Enable Lens Corrections is ticked: untouched photos get the correction switched on, edited photos keep their settings. A camera with interchangeable lenses whose file records neither a lens name nor a lens specification still gets no profile, since any lens could have been on it.

### Choose a lens profile by hand
- When LightCraft finds no lens profile for a raw (the file names no lens, or names it in a way the lens database doesn't know), pick it yourself: Optics ▸ Lens Profile lists the lenses that fit your camera's mount, and typing narrows the list. The photo's Lens field takes the profile's name, and the choice stays when the file is read again (issue #1049).

## 2026-12-02

### Lightroom catalogs with undated photos import again
- A Lightroom Classic catalog with photos of unknown date (stored as `0000-00-00T00:00:00`) no longer stops the whole import with "not a date". Those photos keep the capture time their file gives them, and the import report lists each one under its warnings (issue #5001).

## 2026-12-01

### LUT profiles move with their library
- A library moved or restored to another folder lost its imported LUT profiles without a word: they were still listed and set on their photos, but every render came out as if no profile were set. They are now found in the moved library's Profiles folder, as camera profiles already were. A LUT profile whose file is gone stays in the list, and choosing it says the file is missing instead of quietly rendering with no profile (#4902).

### A new preset no longer takes another preset's place
- Create Preset could give a new preset the id of one already in the list once a preset had been deleted. The two then acted as one, and the second was lost when the library was opened again. A new preset now always gets an id of its own, and a library whose preset file already holds two presets with one id keeps both when it opens, the second under a new id (#4903).

### Importing a LUT profile again keeps the one there is
- Importing a `.cube` profile that was already imported added it a second time, with a second copy in the library's Profiles folder and a second entry of the same name in the profile browser. The same LUT (same profile name, group and table) now returns the profile already there, as camera profiles do; a changed table under the same name is still imported as a new profile (#4901).

### Print shows the photo with its latest edits
- The Print dialog's page could show a photo as it was before its latest edits, for example still in colour after switching it to black and white in Develop, when no grid or filmstrip had shown the photo since. The page now updates each photo to its current edits, as the grid does; the printed PDF was already right (#4849).

## 2026-10-31

### Filter for unrated photos
- In the filter bar, Rating "= exactly" or "≤ at most" with no stars now shows the photos without a rating, as in Lightroom. Before, it switched the rating rule off and showed every photo. "≥ at least" with no stars still shows everything, and the chip above the grid reads "Unrated" (issue #3417).

## 2026-10-29

### Select by a single star rating
- Edit ▸ Select by now lists each rating on its own (★ only through ★★★★★ only) below the “and higher” rows, next to Unrated. Choosing ★★★ only selects the photos in view rated exactly three stars, where before the menu could only select three stars and up (#3311).

## 0.22.0 (2026-11-28)

### ISO for Panasonic and Leica raws
- Panasonic and Leica raws (RW2, RWL and the older RAW files) now import with their ISO. Many bodies used to show none (issue #3508). Photos imported earlier get it with Photo ▸ Reload from Disk.

### Brush Density
- The brush has a Density slider beside Size, Feather and Flow, as in Lightroom: the most a stroke covers, however many times you paint over it (issue #4005). Effect presets carry it with the other brush settings.

### Scripted imports say what they skipped
- `library.import` now reports what its folder walk left out, `skipped: {unreadable, unsupported}`, as `library.importPreview` already did, so a script or MCP client can tell a skipped file from a missing one (#4319).

### The crop shows its size in pixels
- The Crop panel shows the size the crop leaves, in pixels (as a full-size export makes it, such as 2160 × 2700 px), and dragging a crop handle shows it beside the pointer as it changes, so you can keep a minimum resolution while you crop (issue #4106).

### Shift+Tab hides all the panels
- Window ▸ Hide All Panels (Shift+Tab, Lightroom Classic's Toggle All Panels) hides the left sidebar, the right panel, the Presets column and the filmstrip; the next press brings back exactly what was shown, so a panel that was already hidden stays hidden. Showing a panel by hand in between starts over, and with no panel shown and nothing to bring back it shows the usual panels. A keymap that gives Shift+Tab to another command keeps it, and in a text field Shift+Tab still moves the keyboard focus (carries #1195).

### AI Defringe
- Optics ▸ Defringe has an AI Defringe switch with an Amount. It removes colour fringes of every hue (purple, blue-violet and green edges from the lens) with a trained model and leaves real colours alone. Install a model of your own in Settings ▸ AI Defringe: LightCraft comes with none. Each photo's correction is made once in the background and kept, so switching it off and on or moving Amount is instant, and an export makes it if it is missing. See [AI Defringe](ai-defringe.md).

### Space opens a photo from the grid
- In the Grid and the Square Grid, Space opens the active photo in Detail, fitted to the window, as in Lightroom Classic (issue #4417). There, Space toggles the zoom as before.

### Face suggestions match the same person more often
- Each face is now read both as it is and mirrored, and the two are averaged before it is compared with the faces you have named. On the LFW benchmark with AuraFace, about 1 in 6 of a person's photos that used to miss the match bar now reach it, and more for small faces in group photos, with no more strangers matched (issue #1920). Recognising a face takes about twice as long, and the faces already scanned are scanned once more, in the background.

### Pressing at the search box's edge no longer moves the window
- On macOS the top bar is the window's title bar, and the search box's padding around its text still belonged to it: a press there, where a text selection often starts, dragged the whole window instead. The whole box is now the search field's. A click anywhere in it puts the cursor in the field, and only the bar's empty space moves the window (#2807).

### One capture time for several photos
- Edit Capture Time with several photos selected moves them all by the same amount, as before; tick "Give every selected photo this time" under Set date & time to give each of them exactly the time you type instead (issue #4205).

### Import several Lightroom catalogs at once
- File ▸ Import Lightroom Catalog… now takes several catalogs. The first asks where it goes, as before; the others are imported after it, one by one, into the same library, so two catalogs end up in one library without starting each import by hand. Each catalog's result is shown in turn. If an import is cancelled or fails, the rest of the batch is not imported, and closing the destination window without importing drops it.

### Export subfolder variables
- The Export dialog's Subfolder field now supports `{album}` (active album name sanitized for filesystem safety, empty outside an album view), `{date}` (batch export date in `YYYYMMDD`, local time), and `{hour}` (batch export time in `HHMM`, local time). An **Insert…** dropdown next to the field inserts tokens at the cursor. Tokens are stored in presets and expanded at export time, so the same preset produces dated subfolders on every use.

### Edit in Other Editor works again on a photo whose copy was never changed
- Running Edit in Other Editor a second time on a photo, with its first copy left as LightCraft rendered it (the editor didn't open, or was closed without saving), failed with "invalid parameters for `photo.editExternal`", never opened the editor, and left another full-size `-Edit-N.tif` on disk each time. The render is the same bytes as the existing copy, so the library skipped it as a duplicate. The editor now opens that existing copy, and the file just written is removed.

### Heal meets its surroundings (process 14)
- A healed spot is now pinned to the photo around its edge: on a gradient (a sky, a shaded wall, a cheek) it no longer leaves a faint disc or ring, and a dark line a few pixels or more beyond the spot's edge no longer smudges into it. Texture taken from a brighter or darker area keeps its contrast relative to the light where it lands, instead of turning blotchy in shadows or flat in highlights, and Heal and Remove scale the patch's grain to the area around it. Heal, Remove and Clone read their source at whole pixels, so the patch is no longer softened by blending between pixels. Very large spots keep the previous heal. This is rendering process 14: new photos (and Reset) get it, photos you already edited keep their look until you choose Photo ▸ Update to Current Process. See [process versions](process-versions.md).

### Cleaner edges in raw exports
- Exports of raw photos and the 1:1 view no longer draw thin yellow, green or cyan outlines along sharp white edges (a white boat against the sky, window frames), green and cyan rims around small bright reflections such as sunlit wet rock or water, or magenta and green rims around blown-out lights and sky (issue #1328). The colours were made while the sensor's red, green and blue samples were filled in to full pixels: that happened before white balance, and the pixels next to blown-out samples were not recognised as blown out. Both are fixed.
- Dark twigs, wires and leaf edges against a blown-out sky keep their brightness.
- Bright coloured highlights (a setting sun, neon tubes) keep their brightness right up to their blown-out centre.
- Previews of most cameras never showed it and don't change. Previews of cameras with smaller sensors (Bayer sensors under about 4600 pixels on the long side; Fujifilm X-Trans under about 5760 pixels, such as the 16 megapixel X-E1) were filled in the same way and are fixed too. Smart previews of raws that are out of date are rebuilt from their originals once, in the background, when the library is next opened; ones whose original is offline keep theirs until Build Smart Previews runs with it online. Exports and 1:1 views of photos you have already edited change along such edges and in fine detail. Even areas change by about 0.5 ΔE on average (their noise grain is rendered slightly differently), with no shift in colour.

### Synchronize Folder finds new photos in folders beside the catalog
- When a library was made inside a folder of photos (the catalog files next to folders such as `misc/` or `2026/`), Synchronize Folder on one of those folders said the library was up to date however many photos had been added: the scan never looked inside the library's folder, only at the photos already imported from it. It now walks those folders like any other, and so do importing a folder and browsing it in Local. LightCraft's own folders there (`thumbs/`, `Originals/`, `Smart Previews/`, `Profiles/`, `Interop/`, `denoise/`) are still never read as photos, nor is the library reached through a link to it.

### Flatpak updates
- Help ▸ Check for Updates can now reach the release service and update standalone Flatpak bundles. This permissions repair must first arrive through your existing host-side update method. Flatpaks managed by a software repository continue to use its package manager, and launcher-pinned versions keep their selected version.

### Export Effect Presets leaves your originals alone
- Export Effect Presets… (`mask.exportEffects`) now refuses a path that is a photo's original or its XMP sidecar, as the other exports do, and writes the file atomically. It used to write the presets over whatever file it was given, and a failed write (a full disk) could leave a cut-off file where an earlier export was.

### A Channel Mixer in the Edit panel
- The Edit panel has a new Channel Mixer section, above Calibration: three output rows — Red, Green and Blue — each with three sliders saying in per cent how much of each colour goes into it (−200 to +200). It starts neutral, each row taking only its own colour, so existing photos render exactly as before until you move a slider. It is mainly for infrared photography: swap red and blue, or pull down a channel that white balance can't reach (issue #2158). For the usual infrared workflow, click the section's eyedropper and then click foliage — the photo turns neutral there — and press Swap Red and Blue beside it for the classic false-colour look. The spot you click keeps the brightness it has with no mix, whatever mix you start from, and the eyedropper never changes Exposure: when a mix has to be scaled down to fit the sliders, it tells you how much darker the photo came out instead. A spot it can't use (too dark or too saturated) leaves the eyedropper on, so you can click another one straight away. Lightroom has no channel mixer, so these settings travel only with LightCraft.
- Channel Mixer is its own entry in Copy Settings, Sync Settings and Create Preset, separate from Color Mixer: copying the Color Mixer onto an infrared photo leaves its swap alone. With Auto Sync on, the other selected photos get the whole mixer, never a part of it.

### Film grain that looks like film (process V7)
- Grain now comes from a simulated emulsion of crystal layers (after Aurélien Pierre's model): dense, soft and cloudy rather than dots on top of the photo. It fades out towards black and white as on a print, so shadows keep their depth and blown highlights stay clean, and the fit-to-window preview shows the grain you will export. Amount, Size and Roughness keep their meaning and Lightroom Classic's strength and grain size. This is rendering process 7: new photos (and Reset) get it, photos you already edited keep their grain until you choose Photo ▸ Update to Current Process. See [film grain](grain.md).

### Shadows, Texture and the Global wheel closer to Lightroom (process V13)
- Global Shadows eases off at large amounts as Lightroom's does (issue #523): +100 acts at 0.43 of what it did, +52 at 0.6, and small amounts less so (about 12 % less at +10). Strong Shadows no longer lift the darkest tones about 6 L* above Lightroom's render of the same edit. Highlights keeps its amounts, and masks keep theirs. New photos get it; photos edited before keep their look until Update to Current Process.
- A negative Texture smooths at two thirds of what it did: at −27 it took about 8 % more fine detail than Lightroom does. The global colour-grading wheel tints at 0.45 of what it did: a Global tint of 16 made a photo visibly pinker and warmer than Lightroom's (+2.8 a*, +2.2 b*). The shadows, midtones and highlights wheels are unchanged.
- Fitted to 56 Lightroom exports of real portrait edits (Canon EOS R6 and R5 raws): mean ΔE to the exports 9.5 → 9.0, and on the 16 landscape photos the sidecar fixes of #2239 don't touch, 8.4 → 7.8.

### Colour noise reduction (process V6)
- Colour noise reduction removes colour noise at the raw default 25, where it used to leave most of it, and keeps colour edges at high values instead of bleeding them into fringes (issue #815). It filters the colour differences R−Y and B−Y, leaving brightness exactly as it was, along edges found in a denoised guide, and takes isolated coloured specks out. New photos get it; photos edited before keep their look until Update to Current Process. A zoomed view is smoothed like the same part of the whole photo and the export.

### The web build can be embedded
- A page framing LightCraft in an iframe can open it with `?host=parent` and speak to it over `postMessage`, the protocol PdfCraft, GridCraft and DeckCraft share: it hands photos in, receives exports and backups instead of downloads, runs commands and hears whether closing would lose unsaved changes (issue #2270; `docs/web.md`). A parent on another origin, or a page with an opaque origin, keeps the normal downloads.
- A page can also run LightCraft in its own document, with no iframe: `data-host="page"` on the canvas carries the same messages as `CustomEvent`s on the canvas instead of `postMessage` (issue #2270; `docs/web.md`). `?host=parent` wins when a page asks for both.

### A library is written only to the folder it was opened from
- LightCraft wrote a library's files to wherever the library's path led at that moment, not to the folder it had opened. When a share was mounted over the library's folder, or the folder was moved away and another put in its place while the library was open, it wrote into that other folder: it could replace another library's catalog (`catalog.snap` and `catalog.log`) with its own, and closing the library removed the note another program had left in `catalog.lock.owner` to say that it has the library open (issue #3240).
- LightCraft now remembers the folder it opened (its device and inode number) and, before every save, checks that the library's path still leads to it. If it doesn't, nothing is written: not the catalog, its log, the library's settings, the lock note or a thumbnail. The not-saved warning says why, names the path and asks you to put the original folder back; your changes are kept in memory, quitting asks first as it does for any unsaved change, and saving goes on by itself once the original folder is at its path again. That holds for photos, albums and presets; a preference that could not be saved is reported where you changed it, and is written with the next preference you save. Opening the library at that path again takes the lock of the folder that is there now, so it is refused while another program has that library open.
- Saving keeps working after a drive or share is mounted again. A volume that is mounted again gets a new device number, and some file systems number their folders anew at every mount (FAT and exFAT drives on Linux, sshfs). The folder at the path still counts as the one that was opened when it holds exactly the lock note this session wrote into the folder it opened (the note holds a value no other lock's note has), or when it is the same volume mounted again: the same inode number and the same creation time under another device number (a system that doesn't know when a folder was created can't tell that from another folder). On the same device an inode number is given again to a folder made later, so two creation times that are known and differ are two folders. A copy of the library's folder made while the library was open holds that note too and counts as the library, and so does a clone of its volume; a share mounted over the folder, with another library in it or with nothing, never does. A copy lacks the changes made after it was made: they are written to it by the next snapshot, which holds them all, and until then they are kept in memory and reported as not saved. If neither tells, the folder counts as another one and nothing is written.
- Dropping the lock removes the lock note only if it is the one this session wrote, with the bytes it wrote, in the folder it locked or one that holds that note; another program's note is left alone.
- Import ▸ Move removes the originals from the card only after the library's catalog is on disk, not just handed over to be written: when the library can't be saved, the originals stay on the card.
- On Windows a folder's identity isn't available to the program yet (Rust's standard library offers it only on its nightly builds), so there the check notices a path that no longer leads to a folder, not one that leads to another folder; the lock note is protected there too.
- On every system, files outside the library's catalog and settings are still written by path, some of them over what is there: originals copied into the library (always under a new name), Smart Previews, profiles, the face-scan record (`focus-scanned.bin`), the Lightroom import's `Interop` folder, and what is done to the photos stored in the library's `Originals` folder (their sidecars, Save Metadata to File, rename, delete from disk, duplicate and conversion to DNG).

### Remove Hot Pixels
- Detail ▸ Noise Reduction has a new box, Remove Hot Pixels (raws only), on for newly imported raws (issue #1345). At high ISO single photosites read far brighter than all their neighbours and turn into small red, green or blue dots that noise reduction only makes fainter. They are now replaced before the raw is developed. A point of light spread over neighbouring photosites, such as a star, is kept; untick the box for star fields that need every single-photosite point. Photos edited earlier keep their look: the box is off for them.
- Raws you haven't edited that were imported before the box existed show their camera's preview again, as their thumbnail and as the loupe's first picture, instead of being developed from the raw for the thumbnail (issue #4255). The box doesn't count either way: a raw whose only change is Remove Hot Pixels switched on or off keeps its camera preview too.
- A raw that would have more than 0.2 % of its photosites replaced is left unchanged: such a photo doesn't look like hot pixels on a sensor. Stars and other points of light that are kept don't count, so a dense star field still loses its hot pixels. Settings ▸ Performance ▸ Hot pixel limit sets the share (0.05 % to 1 %).
- Raws you haven't edited that were imported before the box existed no longer count as edited (issue #4255): they lose the edited badge in the grid and filmstrip, the Edited filter and smart albums with a Has Edits rule leave them out, leaving one no longer saves an automatic version, and lens data read later (Reload from Disk, a lens database update) turns their lens correction on, as for other unedited raws. The box doesn't count either way: switching only Remove Hot Pixels on or off isn't an edit, unless the raw has a recorded import look (a default preset records one only when it changes the settings, so a raw imported with a preset that leaves the camera defaults has none).

### Raising Exposure keeps raw highlights (process 5)
- Raising Exposure on a raw no longer turns the brightest tones the sensor recorded white (issue #1632). The tone curve now eases into white a stop at a time instead of reaching it within about a stop of the sensor's white: at Exposure +1 and +2 a sky, a lit wall or a face keeps its detail where it used to go flat white. At Exposure 0 the brightest tones render a few codes darker (on average 1 code or less on the photos measured), and fully clipped areas such as a blown sky stay slightly below pure white until Exposure lifts them further. A DNG whose own tone curve already reaches white at the sensor's white renders as before. This is rendering process 5: new photos (and Reset) get it, photos you already edited keep their look until you choose Photo ▸ Update to Current Process. See [process versions](process-versions.md).

### A synchronize canceled at the very end says it finished
- Canceling Synchronize Folder when it had already handed over its last piece of work still showed "Stopped · Imported N", although every photo had come in. "Stopped" now appears only when something was left undone; a Cancel that arrives too late to stop anything shows the normal result.

### No point added on top of another on the point curve
- Clicking the point curve's graph level with a point, but away from it, added a second point at the same spot in the input range, and the curve fell off a cliff between the two. A drag already kept a point at least 1 % of the graph from its neighbours (neighbours less than 2 % apart, as in a curve stored before this change or read from a file, leave no room: the dragged point stays midway between them); adding a point now keeps the same distance from every point, so a click or a drag that begins that close to a point adds nothing.

### The targeted-adjustment button is a plain ring with a dot
- The Tone Curve's targeted-adjustment button (and the label before the Color Mixer's Hue / Saturation / Luminance tabs) drew a ring with a pair of arrows jammed against it, which looked like one blob and sat off-centre in its button. It is now a ring with a dot, centred, as the tool looks in Lightroom Classic. The tooltip and the message shown when the tool is on still say to drag up or down on the photo.

## 2026-11-02

### The Windows title bar is readable from the moment the window opens
- When LightCraft's appearance differs from the one set in Windows (the dark default on a light Windows, for one), the title bar kept the system's colour with the title in LightCraft's, so the title looked blank until focus moved to another window. It now takes LightCraft's colours as soon as the window has focus.

## 2026-11-01

### Moving photos to a network share is about nine times faster
- Moving photos to a folder on another disk or a network share (dropping them on a folder in Folders, Move to Folder…) and importing with Copy or Move to another disk now write each file in 1 MiB pieces instead of 8 KiB ones. On a network share every write waits for the server: a 24 MB raw took about 13 s to copy over gigabit Ethernet to an SMB share, and now takes about 1.4 s (issue #3561). Each copy is still synced to disk and compared with the original, and a move removes the original only after that.

### Korean and Vietnamese text in exports draws whole
- macOS often stores Korean file names decomposed (NFD), each syllable as its jamo. Contact-sheet captions, export watermarks, slideshow overlays and print page text drew those as loose jamo (`ㅈㅔㅈㅜㄷㅗ` for `제주도`), and decomposed Vietnamese letters lost their stacked marks. Text is now composed before it is laid out, so both draw as they do in the app (issue #3480, #3277).

## 2026-10-31

### Find Similar Photos no longer freezes the window
- The first search reads every photo in the library, and it did that on the thread that draws the window, so in a large library the app stopped responding and Windows offered to close it (issue #3468). The photos are now read in the background: a "Find Similar Photos" row in the activity stack counts them, you can keep working meanwhile, and its ✕ stops the search. A stopped search leaves the view as it was, and the next one goes on from what was read. The menu item is off while a search runs, and opening another library stops it. When a search ends the grid shows the photos it found, also from the Photo menu, and a message says how many. `library.findSimilar` from the control channel and `mcp --connect` still gets `{photos}`, now when the search ends; a caller that stops waiting (the control server gives a request 60 s) can ask again once that search has ended (while it runs, a new request is refused as already running), and what was read isn't read again.

## 2026-11-01

### Import a Lightroom catalog backup as it is
- File ▸ Import Lightroom Catalog… also takes the `.zip` backups Lightroom Classic writes in its `Backups` folder (issue #2592), for when Lightroom and its catalog are gone and only the backups and the photos are left. LightCraft unpacks the catalog into a temporary folder in the library, imports it and deletes the copy; the zip is not changed. Open Library given a `Backups` folder, or one of its dated folders, offers to import the backup.
- Importing a backup of a catalog you already imported no longer adds every collection a second time: collections are matched by the catalog's own id, which its backups keep, instead of by the catalog file's path.

## 2026-11-04
### Remote SAM worker recovers from accept errors
- A transient connection-accept error is logged and retried after a short pause, so one failed accept no longer stops the remote Metal worker (#2574). Startup validation and bind failures still report an error.
### Reference View's empty state paints on every platform
- Its instruction now uses the supported menu arrow symbol, avoiding a missing-glyph panic while the view is drawn.
### Opening an image at launch honors the Detail startup view
- When LightCraft starts with a new or already-catalogued image path, an explicit Startup View → Detail View opens the selected image in Detail after the asynchronous import completes. Grid and Last continue to open launch files in Photo Grid. Populated-library launches without image arguments keep their saved view. (#3028)
## 2026-10-30

### The pointer stays visible in the Flatpak on GNOME Wayland when its cursor theme loads by name
- In the Flatpak on a Wayland desktop without the cursor-shape protocol (GNOME 46, for one), the mouse pointer could vanish for good after Crop & Rotate or a brush hid it: the sandbox couldn't see any cursor theme. The Flatpak now points at the host's cursor themes, as VectorCraft's does (issue #1657). Where the host's default theme is a symlink the sandbox can't follow (Ubuntu's `/etc/alternatives`), name a theme once: `flatpak override --user --env=XCURSOR_THEME=Adwaita ai.storyteller.lightcraft`, with in place of `Adwaita` any cursor theme installed in `/usr/share/icons` or `~/.local/share/icons` (a theme in `~/.icons` also needs `flatpak override --user --filesystem=~/.icons:ro ai.storyteller.lightcraft`).

### ↑ and ↓ keep the Survey together
- In Survey (N) and Compare (C), ↑ and ↓ now step through the photos on screen, as → and ← do. Before, they ran the grid's Photo Below and Photo Above, which selected a single photo, so the survey shrank to that one photo (issue #3640).

### The web version no longer offers a Lightroom catalog import it can't do
- In LightCraft in the browser, File ▸ Import Lightroom Catalog… did nothing when chosen: the browser build can't read a Lightroom catalog and has no dialog to pick one. The item is now greyed out there, as Import from Folder… already is without a folder dialog (the empty library already left the button out). Run any other way (a key you gave it, the command palette, an agent) without a path, it and the folder and tracklog imports and Find Missing Photos… say there is no file or folder dialog instead of doing nothing (issue #3655). The desktop app is unchanged.

### Lightroom catalogs with a print inside a collection import their collections
- Lightroom Classic can keep a saved print, book, slideshow or web gallery inside a plain collection, but a LightCraft album sits only inside a folder. Importing such a catalog stopped at the end with "parent must be an existing folder" and brought over no collections, and photos whose originals were offline were lost with them (issues #2165, #2532). Such a collection now joins the nearest collection set above it, or the top level, and the import result names it under warnings; so does one whose parent is system-only or gone from the catalog.

### Lens distortion correction for the Sony A7 III
- Raws from the Sony A7 III (ILCE-7M3) now get the camera's own distortion correction, read from the file, like the A7R IVA's: straight lines stay straight at wide angles (the FE 16–35 F4 ZA at 16 mm shifts detail near the corners by up to about 40 px on a 24 MP photo) and at long ones (the FE 28–70 at 70 mm). Measured against the camera's JPEG, the median error is well under a pixel (up to about 1.5 px in the 16 mm corners). Optics ▸ Enable Lens Corrections turns it off and Profile Distortion scales it; photos imported before this pick it up with Photo ▸ Reload from Disk. Vignetting and chromatic aberration from Sony files are not applied yet.

### Lens corrections without grey corners
- Lens profiles, the camera's own distortion correction, manual Distortion and Chromatic Aberration now crop just inside the corrected photo, as in Lightroom, so no grey corners or edge marks show. Perspective corrections still need Constrain Crop to do the same.

### The Flatpak may talk to the accessibility bus
- The Flatpak package now has access to the accessibility bus (`org.a11y.Bus`) and no other new permission; its network, Pictures folder and GPU access are unchanged. Without it the sandbox hid the bus, which AccessKit needs to reach a screen reader such as Orca; this has not been tried with Orca yet. The Flatpak build is the only one affected.

### A keyboard shortcut for Clear Color Label
- Clear Color Label is now a command of its own in Help ▸ Keyboard Shortcuts, so it can have a key like Set Rating or Set Flag; before, only the red, yellow, green and blue labels (6–9) had keys and clearing a label was menu-only. It has no key until you give it one. Photo ▸ Set Color Label ▸ None runs it and shows its key. The key clears the label of the selected photos as one undo step, only the active photo in Compare and Survey, and moves on with Auto Advance, as the other label keys do.

### Samsung panoramas import
- Some panoramas from Samsung phones were refused as truncated ("the image data doesn't end with an end-of-image marker"), although other apps open them whole: their image data runs straight into the Samsung (SEF) block at the end of the file, with no end-of-image marker in between. When the file ends with a valid SEF block, the image now ends where that block begins, so these photos import, show and build previews. A JPEG that is really cut short is still refused.

### Photos waiting for a library wait for a running import too
- Photos given on the command line or dropped on the launch list are imported once a library opens. If another import or a Synchronize Folder is still running then, they now wait for it to end instead of being dropped, and a message says so (issue #2779).

### Export sizes keep the pixels typed
- Export ▸ Image Sizing kept pixel sizes only in steps of 16, so a typed 1080 became 1088 and 3000 became 3008. The long edge, short edge, width and height fields now keep any whole number of pixels.

### The control channel refuses pointer positions that aren't on any screen
- `ui.click`, `ui.move`, `ui.drag`, `ui.dragWidget`, `ui.pointer` and `ui.scroll` with a coordinate or delta far past any screen (such as `1e308`) used to queue an infinite or NaN position. A debug build panicked on it and a release build handed it to every widget. Numbers outside ±1,000,000 are now an error, and nothing is queued.

### The histogram stays SDR when HDR is switched off
- After an HDR edit was dragged and HDR was then switched off, dragging a slider showed the old HDR histogram (with its SDR / HDR colour bar) again until the drag ended. The histogram now follows the edit: an SDR edit shows the SDR histogram while you drag, too.

### At most 64 red eye corrections per photo
- Every pixel of a render goes through every red eye correction, so a sidecar, preset or agent with thousands of them could stall a preview or export for hours. A photo now renders its first 64, and Red Eye refuses a 65th.

### 可靠性
- A damaged or crafted Olympus ORF, Samsung SRW, Sony ARW or Pentax PEF whose strip sizes add up past the largest 64-bit number no longer crashes LightCraft (debug builds) when it is read: the file is refused, or read as far as its data go.

### A colour-range mask keeps at most 64 samples, however it arrives
- A colour-range mask compares every pixel with every colour it has sampled, so a mask with thousands of samples could stall a render or export, or lose the GPU for the rest of the session. `mask.add` and `mask.update` already kept the first 64; a sidecar's `lc:settings`, a preset, `develop.merge`, `render --settings` and the catalog and edit history now keep the first 64 too, in order, and the extra ones are skipped as they are read. Masks made in the app (up to 5 samples) are unchanged.

### A SAM 3 model in the wrong format says so
- Object and Describe need `model.safetensors` from `facebook/sam3` in the Hugging Face format. The `sam3.safetensors` on community mirrors is Meta's original checkpoint, with other tensor names; installed in its place, AI masks failed with "unsupported dtype C64". LightCraft now says that the file is Meta's original checkpoint and which file it needs instead.

### 可靠性
- A photo with a mask id at the 32-bit limit (from a damaged or hand-edited sidecar, a paste or an agent) no longer breaks the masks added after it: new masks, duplicates and the masks of a preset each get an id no other mask has. Before, the next id wrapped around to 0, so a second new mask shared the first one's id (debug builds crashed).

## 2026-10-29

### A person's page opens in seconds in a large library
- Finding the unnamed faces that look like a person (a person's page, and again after each face confirmed there) now runs on every processor core, and each comparison of two faces uses the processor's vector instructions. In a library of 92 000 unnamed faces, a person with 4 100 named ones is estimated to have taken about 2 minutes 40 seconds on one core of an Apple M1 Pro, with the window frozen, and now about 3 seconds (both measured on 3 000 of those faces, 5.3 s and 0.1 s, and scaled up). Name suggestions and the order of the unnamed faces get the faster comparison too.

### Move Folder To… no longer freezes the window
- Move Folder To…, in the menu of a folder in Folders or Local, now opens its folder dialog the way Import and Move to Folder… do: the window keeps drawing and answering while you choose, and the folder moves when the dialog closes, with the same "Moved; N photo(s) relinked" message. Before, the dialog held up the whole window until it closed; on Linux with X11 the app could stop responding altogether. While the dialog is open, another library can't be opened (the move belongs to the library it was started in), and while Open Library… or New Library… waits for its folder, Move Folder To… is unavailable.

### A library on a disconnected drive is reported at launch, not replaced
- When the library LightCraft last opened is missing at launch, because its drive or network share isn't connected yet or it was moved, the window now says it couldn't open the library and offers Try Again, Choose Another Library…, Continue Without Saving and Quit. Before, LightCraft quietly made a new, empty library at that path, filled it with the demo photos and opened it, so it looked as if the photos and edits were gone. Nothing is written there now, and Try Again opens the library once its drive or share is back: on an empty folder left in its place, such as a share's mount point, it says so again instead of making a new library there. A library folder LightCraft isn't allowed to read is reported as unreadable, with the system's reason, not as gone. A library given with `--library` or `LIGHTCRAFT_LIBRARY`, and the default location on first launch, are still created as before.

### The histogram's clipping buttons read in light themes
- The two buttons at the histogram's top corners (shadow and highlight clipping) are no longer near-black tiles with a grey chevron. They take the theme's own raised fill, and the chevron stands out from it in Charcoal, Midnight, Silver and Paper alike.

### Object and Describe masks show their pins
- With Show Pins on, an Object mask now has a pin where you first clicked the object, and a Describe mask has one in the middle of what its description found. Before, these masks had no pin on the photo, so they couldn't be picked there. Clicking a pin selects its mask; dragging it changes nothing, as these masks follow what they selected. With the Object tool on, a click on another mask's pin selects that mask too, instead of adding a click to the selected Object mask, and a click on the selected mask's own pin adds nothing. Subject, Sky, Background and the range masks still have no pin.

### A dialog no longer dims the macOS title bar
- On macOS the top bar is the window's title bar, and the window buttons drawn over it stayed bright while a dialog dimmed the bar under them. As under a macOS sheet, the dialog's backdrop now leaves the bar alone: its buttons are inactive, a click on it does not close the dialog, and dragging its empty space still moves the window. Windows, Linux and full screen are unchanged.

## 2026-10-28

### The empty photo grid names Import Photos' shortcut as it is bound
- When a view is empty and the way in is File ▸ Import Photos…, the message under "No photos" used a fixed "Cmd+Shift+I" (or a translation's fixed copy of it) whatever the platform or the binding. It now shows the key as the menu bar writes it (on a Mac its glyphs, elsewhere Ctrl+Shift+I) on its own line under the sentence, follows a remapped key, and names no key when Import Photos has none. The sentence now wraps in a narrow window instead of running off its edge.

### The photo in Detail is named with its file for screen readers
- With VoiceOver, the photo in Detail view is now announced with its file name, rating, flag and colour label ("Photo: IMG_0042.JPG, rating 4 of 5, picked") instead of only "Photo", as the grid names the same photo.

### The grid's thumbnail size slider is a slider to screen readers
- With VoiceOver, the Thumbnail size control at the right of the grid's bottom bar is now announced as a slider with its value and range, instead of a button with no value. Increment and Decrement (VoiceOver's Control-Option-Up and Down) and, while it has the keyboard focus, the Up and Down arrow keys change it by one step, as the `=` and `-` keys do.

### Local's standard places can't be renamed by mistake
- The Pictures, Desktop, Downloads and Home rows of Local no longer offer Rename Folder… or Move Folder To…. Before, the Rename prompt began with the row's translated label rather than the folder's name, so in German pressing OK on “Bilder” renamed your real Pictures folder to “Bilder”, and Home could be renamed the same way. Folders inside them, and folders you keep in Local with Browse Folder…, rename as before, starting from their real name. The `folder.rename` and `folder.move` commands now refuse the home folder and its Pictures, Desktop and Downloads too, so a script or an agent can't do it either.

### The window's parts are named for screen readers
- The top bar, the tool strip and the bottom bar are now announced as toolbars (Top bar, Tool strip, Bottom bar), and the sidebar (Library), the photos, the Tools panel (or Presets) and the filmstrip as landmarks, so a screen reader can list them and jump to one instead of walking every control. Nothing on screen changes. Not yet tried with a real VoiceOver session.

### Dialogs are exposed to screen readers as dialogs
- Export, Settings and the other dialogs, the library chooser and the prompts that stop the window (the quit question, a library that could not be opened, a settings file problem) are now exposed to screen readers as dialogs: modal ones, so the rest of the window is marked as blocked while one is open, and an alert dialog for the prompts. The answer to Check for Updates is a dialog too, but not a modal one. Before, each was a plain group that only carried the dialog's title.
- An alert dialog also carries what it says as its description: a screen reader can read the library problem's path, error and explanation, or a prompt's text, together with the dialog.

### Screen readers no longer read the shortcut with every button name
- Icon-only buttons (the tool strip, the view buttons and Before/After and Filmstrip in the bottom bar, the top bar's Import Photos…, the mask overlay and White Balance Selector buttons, the slideshow controls) are now announced by their label alone ("Edit", "Presets", "Photo Grid"), and the shortcut is the button's description ("E", "Shift+P", "G"), which VoiceOver reads after a pause or on request. Before, it read "Edit (E)" every time it landed on the button. This holds in every language, including Japanese and Traditional Chinese, which write the shortcut in full-width brackets. The tooltip you see on hover is unchanged.

## 2026-10-27

### One feedback row in the macOS Help menu
- On macOS the Help menu showed macOS's own "Send LightCraft Feedback" row above LightCraft's Send Feedback…. Only LightCraft's row is left; it opens a new issue on the project's GitHub. (A `--memory` session doesn't change that setting, so on a Mac where LightCraft only ever ran that way macOS's row stays.)

### The Edit menu loses its Language submenu
- Choose the interface language in Settings ▸ General ▸ Language, which already lists every language. Edit no longer carries 18 more rows for it, on any platform.

### The Edit menu groups Select Only Active Photo and Paste Settings from Previous with their kin
- Select Only Active Photo now sits under Deselect All, and Paste Settings from Previous under Paste Selected Settings…, instead of both after Settings…, near the end of the Edit menu. On macOS, where Settings… lives in the application menu, the Edit menu no longer shows two separator lines in a row.

### Screen readers name the sidebar's disclosure triangles
- Each triangle in the left sidebar (album folders, local folders, By Date, imported folders, keywords) and in the keyword list now says which row it opens or closes: "Expand Travel", "Collapse 2026". They were all named just "Expand" or "Collapse", so VoiceOver read a list of identical buttons.

### Screen readers and Voice Control name the grid's date headers as they read
- A date header in the photo grid is now named with the text it shows ("Sunday, 20 September 2026 · 1 photo"), where it was named with the bare date key ("2026-09-20"). VoiceOver reads what a sighted person reads, and Voice Control's "click Sunday" finds the header.

### Reading a photo from a network share asks the server less
- Checking a photo (before an import, and for Reload, Recheck, Relink and Convert) asked for the file's size, then opened it, then asked for its modification time as a question of its own. It now opens the file once and reads both from the open file, so each photo costs the server fewer round trips (about a quarter less time to read a set of photos from an SMB share, in one measurement on one share). What is imported and the messages for a file that can't be read are the same.

### A refused name prompt stays open and says why
- A one-line prompt (Rename Folder, New Folder on Disk, the preset and version names, New Library for a name it can't use, Auto-Tag from Tracklog) that the app refuses, for example a folder name that is taken, now stays open with what you typed and shows the reason, so you can change the name. Before, it closed without a word. A New Folder on Disk that works now says so: “Created folder “Selects” in “2026/Shoot””. Cancel and Esc still close the prompt.

### The macOS menu bar shows every row
- File ▸ Export… no longer reads “Custom…”, File ▸ Export with Preset keeps its Custom… row, and Photo ▸ Add to Album keeps New Album…. When two menu rows ran the same command, the menu bar left the second one out and gave the first one its label; now each row is its own item and a click on either one runs the command. The View menu now also lists its second Layout Image row (without a key), as the in-window menu does.

### Shortcuts read the same way everywhere on macOS
- Wherever LightCraft shows a shortcut (the menu bar's labels, a button's tooltip, the empty-library hint, the line under "No photos" in an empty album, the Keyboard Shortcuts dialog and its search) it lists the modifiers in the order macOS menus use, Control, Option, Shift, Command: `⇧⌘I` where it used to say `⌘⇧I`. The line under "No photos" also shows the shortcut as it is bound now, and as Ctrl+Shift+I on Windows and Linux, where it always said Cmd+Shift+I. Windows and Linux otherwise keep the order a shortcut is written in.

### Screen readers name a slider's value field "value"
- The number beside a slider is now named "Exposure value" (the slider's name and "value"), and "Click to type a value, drag to change it" is its description. It was named "Exposure: Click to type a value, drag to change it", so VoiceOver read the whole sentence each time it reached the field, once for every slider in the Edit panel.

### The Window menu lists the open windows
- On macOS the Window menu now shows a row for each open window (the main window, and the second one from Window ▸ Second Window while it is open), below Bring All to Front. Before, the menu ended at Bring All to Front and listed no window. macOS also adds its own window items there: Fill, Center, Move & Resize and Full Screen Tile on macOS 15 and later, and Minimize All, Zoom All and Arrange in Front while Option is held.

## 2026-10-26

### Panels come back as they were
- Close Masking, Crop, Remove or Red Eye and the panel you came from is there again, at the same width and scroll position, and the photo doesn't move; if the panel was hidden, it stays hidden. Pressing a panel key a second time (I for Info, M for Masking, C for Crop, H for Remove) or its tool-strip button puts back exactly what the right column showed before: Edit → I → I is Edit again, Masks → I → I is Masks, and a closed panel stays closed.

## 2026-10-25

### Import from Folder… offers the photos you browsed in Local
- A folder you browsed in Local no longer shows its photos as "In library" and out of reach in the Import review: they are offered, checked, and importing them brings the browsed photos (with their edits) into the library where they are. Copy and Move still leave them out, since they can't be copied from where they already are, and the review says keywords and presets apply to new files only when they are set for such photos.
- A copy you only browsed in Local (another path with the same content) no longer makes the import report "already in the library", even after the library photo was permanently deleted and the library reopened, and a library photo with the same content is matched before a browsed copy is promoted. Several browsed copies of one file import once.
- Files with the same content as a browsed photo are listed as identical copies in the folder, not as already in the library, which doesn't have them. With Copy or Move, which leave the browsed photo out, the first of those files that isn't browsed itself is offered and checked instead, so that content can still be copied in from the folder.
- A browsed file that another application replaced since (its size on disk is no longer the one that was browsed) is read again: it is compared with the library by what it is now, and importing it brings its record up to date (size, dimensions, content) as it joins the library.

### A one-field white balance edit no longer shifts the other one
- Settings that name only a white balance temperature, or only a tint — `develop.merge`, `lightcraft-cli render --settings <partial JSON>`, an MCP `set_develop {settings: …}` call, or a hand-written preset naming one of the two — used to change the colour balance of photos they never mentioned. On a raw edited in Kelvin the field the partial left out was re-read on the other scale: `wb {temp: 5800}` on a photo at 5000 K / +12 tint came back at 5800 K with the +12 read as a relative shift, moving the green–magenta balance by a visible amount. The kept field now carries the look the photo had, and the result is stored on the scale that photo is edited on.
- The same partial on a photo still on As Shot — or on a named white balance preset, on a raw with a Kelvin scale — stored the number without any render ever reading it: those modes answer their own white, so the panel showed 5800 K over a picture still at the file's white. That white is now written out as Custom values before the partial lands; a partial that names a mode itself still gets that mode.
- Presets made from a photo and the crs / XMP and Luminar importers name mode, temperature, tint and scale together, and partials naming both fields (or neither) behave exactly as before; a partial that says `"scale": "kelvin"` is still read in Kelvin.

### JPEG ICC chunks are validated before colour conversion
- JPEG ICC profiles are assembled only when every chunk is present exactly once, the sequence numbers and declared totals agree, and every APP2 segment is complete. Reordered valid chunks still work. An invalid sequence uses the existing unsupported-profile sRGB fallback, including when the JPEG is a raw preview.

## 2026-10-26

### Pushed shadows of raws no longer turn magenta
- Raw decoding no longer clips each colour channel at zero. Near black, sensor noise through the camera's colour matrix has negative values, and clipping kept only the positive half of each channel's noise, so dark areas pushed up came out purple or magenta, most visibly with saturating camera profiles. In the fitted view, thumbnails and other views smaller than the photo, where neighbouring pixels are averaged first, pushed shadows now keep their real colour (a lens-cap frame pushed 4 EV rendered magenta; it is now black), and cached thumbnails are rendered again. At 100% and in full-size exports white balance still clips each channel before noise reduction (#840).

### `>=` and `<=` work in the search box
- Fielded search tokens now take inclusive comparisons: `rating:>=3`, `iso:<=400`, `f:>=2.8`, `focal:<=50`. Before, the `=` was read as part of the number, so such a search quietly showed no photos at all.

### Keywords
- **No more ghost text in the Keywords list.** Some cameras write their whole keyword list as one metadata entry, a keyword a line; LightCraft now reads it as one keyword a line, and repairs libraries that already hold such a keyword when they open. A name with a line break in it is drawn on one line in the sidebar and the Keyword List.

### The mask overlay shows when it helps
- One rule now decides when a mask's overlay covers the photo: when you switch it on with **O** (or the eye by the Masks title), while the pointer is on one of the mask's parts (the rows under its name) or its pin, or by itself for a mask that has no settings yet, so you see what it selects. The pointer on the mask's own row shows nothing, so its eye switches the effect on and off with nothing over the photo. A mask with settings (its own or a preset's) never shows the overlay by itself, so you can judge its effect: picking, creating, duplicating or adding to such a mask no longer covers the photo. While a slider is at work nothing covers the photo, not even an overlay switched on with O; it comes back when you let go. During a mask drag or a brush stroke, hovering shows no overlay; an overlay switched on with O, or a mask without settings, keeps showing what it selects. While an Object click or a description is still being computed, no stand-in overlay shows.
### Color Mixer: HSL
- **Color Mixer: HSL**, laid out as in Lightroom Classic: **Mixer | Point Color** tabs, then **Adjust: HSL / Color**. HSL shows **Hue, Saturation, Luminance** or **All** (the three stacked, each with its heading): eight colour sliders each, with coloured tracks, and a targeted adjustment per group. HSL is the default and your choice is remembered. Point Color is now the Color Mixer's second tab.
### Import rename numbering stops safely at its limit
- Copy and Move imports can use the last representable rename number once. If more renamed files remain, each is reported as failed with guidance to lower `renameStart` or leave `rename` blank; completed transfers stay accounted for and catalogued. A `renameStart` value outside this platform's range is rejected before setup.

### Incomplete timestamps no longer become plausible photo times
- An ISO date ending in `T`, a clock with extra components, or a malformed fractional second is no longer read as a different valid time. XMP keeps the original property available and can use the next valid capture-time field; GPX treats an invalid point time as untimed, so it cannot tag a photo at a fabricated time.

### Invalid EXIF capture clocks no longer become plausible dates
- An EXIF capture time with extra clock components is ignored as a whole. LightCraft can use a valid DateTimeDigitized, IFD0 DateTime or embedded XMP value instead, while All Metadata continues to show the original tag. This also keeps malformed timestamps from creating false matches when geotagging from a track log.

### Drags reach the screen a frame sooner
- The window queues one frame ahead of the display again instead of two, as eframe does by default (since #136 it used egui-wgpu's high-throughput setting). Sliders, crop handles, brushes and every other drag show up one display frame sooner: 8.3 ms at 120 Hz, 16.7 ms at 60 Hz. On a MacBook Pro at 120 Hz, a heavy develop drag went from about 18 ms to about 10 ms between a frame being handed to macOS and macOS compositing it, with the same 120 frames a second. On a Mac the window also holds one drawable less: its width × height × 4 bytes, 15–22 MB for a 1200–1500-point-wide window on a Retina display.

## 2026-10-24

### Reduce motion
- **Settings ▸ Interface ▸ Reduce motion** (`view.reduceMotion` for scripts and agents) turns off the animations that move or turn: a click on the photo or Z zooms at once instead of easing in, the interface's own small easing stops, every spinner (a busy button's too) becomes a still dot, and every sweeping progress bar becomes a still segment, and scrolling to a photo (the grid and the filmstrip following the active photo) jumps instead of gliding. Fades that tell you something changed (toasts, the slideshow's crossfade and its control bar) stay. On macOS it follows System Settings ▸ Accessibility ▸ Display ▸ Reduce motion until you change it in Settings; **Use the system setting** beside the tick box hands the choice back. On Windows, Linux and the web version it is manual for now (off by default). Pinch and scroll zoom were never animated.

### Settings has a filter that finds a section on whatever tab it is
- Settings has a filter above its tabs. Type a word, or part of one, and the sections that have it are listed with the tab each is on, whichever tab was open: the names of tabs and sections, labels, buttons and explanations are all looked through, and every word typed has to be there. Click a section (or press Return for the first, or ↓ to go down to them) and its tab opens at it. Esc empties the filter; a second Esc closes Settings. The choices of a closed list and tooltips are not looked through. Scripts: `field:settingsFilter`, `settingsFound:<tab>:<section>` for each section found, and `heading:<its English name>` for where a section starts, whatever the interface language.
### AI Denoise follows the photo's real noise
- The built-in denoiser used to read a photo's fine texture as noise, so it always believed a photo was at least as noisy as about ISO 12800 and over-smoothed quiet photos while under-cleaning noisy ones. It now measures each colour channel separately, ignores texture, and sets its strength from the noise it actually finds. On clean photos from a Canon EOS R and an R6 Mark III with noise added at real ISO levels, the result at ISO 25600 is 2.2 to 2.7 dB closer to the original, and at ISO 51200 about 5.5 dB closer; at ISO 6400 it is 0.6 to 1.0 dB closer, and quiet photos are no longer smoothed needlessly. Photos denoised before are denoised again when they are next needed. See [AI Denoise](denoise.md).

### Better built-in AI Denoise
- The built-in denoiser now cleans with block-matching collaborative filtering: similar blocks of the picture are grouped, transformed together and thresholded, so more fine detail survives at the same level of cleaning. On a public raw with added noise it scores 0.25 to 0.6 dB higher than before at every noise level and keeps more texture at medium to extreme noise (medium: 44 % of it against 42 %; extreme: 12 % against 9 %), a little less at light noise (58 % against 62 %), with no colour blotches or isolated specks. It is as fast as the old filter on the processor, and when the computer has a graphics card that is faster it runs there: on an RTX 4080 SUPER a photo's tiles go about 6 to 10 times faster, with the same picture (Settings ▸ AI Denoise ▸ Run on chooses; Automatic times both). Photos denoised before are denoised again the next time they are needed. See [AI Denoise](denoise.md).

### Imports and moves on a network share ask it less
- Import no longer asks a network share about each photo's `.xmp` sidecar (up to nine names, each a round trip) when the folder's listing, which the import or the Add Photos review has already read, shows there is none. A sidecar in any letter case (`.xmp`, `.XMP`, `.Xmp`, or `<file name>.xmp`) is still found and read. A folder that changed since it was listed, or was too recently changed to tell, is asked about photo by photo. For the folders that have not changed since the review listed them, importing the photos picked in the review also stops asking the share whether each one is a file or a folder before the first one is handled.
- Renaming photos, moving them to another folder, and undoing either look for their sidecars in one listing of each folder that eight or more photos leave, instead of asking for four names per photo. Sidecars the listing shows still move with their photos (`.xmp` or `.XMP`, as before).
- Folders that could not be listed completely or whose time can't be read, and files you add one by one, are checked as before.

### Drag and drop says what a drop will do
- Photos dragged over an album now say how many a drop adds ("Add 2 photos to “Garden”"), or "Already in “Garden”" when it holds them all, in which case letting go does nothing at all (no undo step, no message). When some are there already, the message after the drop says how many. Over the Keyword List, the label says how many photos get the keyword, or that they all have it.
- Rows that can't take photos now show it instead of staying silent: a smart album, an album folder and the Keywords in the sidebar show the not-allowed cursor while photos are over them, and letting go says why and where to drop instead (Edit Smart Album…, an album inside the folder, the Keyword List).
- A keyword dragged over itself or over a keyword inside it shows the not-allowed cursor and says "Can't go inside itself".
- Esc gives up a drag of photos, as it already did for albums, sidebar sections and keywords: that press ends the drag and does nothing else (it does not also close a dialog, leave full screen or light back on). A drag started before entering full screen or a slideshow now ends with the mouse button, so Esc works there again.
### A library keeps a copy of itself before it is upgraded
- Opening a library saved in an older catalog format upgrades it, and versions that don't know the new format can't open it afterward. In the desktop app, the library as it was is now kept beside it (`catalog.snap.v<format>-<seq>`, `catalog.log.v<format>-<seq>`), and LightCraft says where once: to go back, see `docs/catalog-persistence.md`. A library that can't be kept is not upgraded. The browser build keeps no copy (it always runs the newest version).
### A right-click on a text field while you carry photos opens no menu
- While you drag photos from the grid, a right-click on a text field, such as the search box, opens no Cut, Copy and Paste menu. Before, the menu opened over the field the photos were on. Right-clicking a field without a drag works as before.

### Typed GPS coordinates are validated before editing metadata

- Entered coordinates must contain a complete decimal or degrees/minutes/seconds value. Unknown text, exponent notation, wrong-axis or conflicting hemispheres, and minutes or seconds outside [0,60) are rejected instead of being silently ignored and reinterpreted. A rejected GPS value also leaves the other fields in the same metadata edit unchanged.

### The Slideshow settings page stays put while the preview renders

- In Settings ▸ Slideshow, the line under the slide preview ("The selected photo as a slide…") now shows from the first frame instead of only once the preview has finished rendering. Before, it appeared with the render, pushing the page below it down by a line, so a click made in that moment could land beside the control you aimed at.

### A refused move no longer switches the Move Photos question off
- Ticking Don't ask again in the question that appears when you drop photos on a Folders row used to be remembered even when the move was then refused (for example because a file of the same name is already in that folder). The choice is now kept only once the move has started, so a refused move leaves the question on.

### Importing a folder from a network share waits less
- After the import review, the import used to check that each photo was still as the review had seen it by asking the disk about one photo after another, so on a network share every photo waited for a round trip to the server. It now asks about up to 16 photos at a time, the same wait for every 16 instead of for each one. Reading the photos in the review is unchanged.
- Looking for each photo's `.xmp` sidecar, which asks the disk several names for every photo, also goes up to 16 photos at a time.

### Original export checks embedded place names when removing location
- Original copies are refused when “Remove Location Info” is enabled and the source contains GPS or a nonblank sublocation, city, state or country. Use JPEG or TIFF for rendered output; DNG is available for raw photos.

### Auto straighten finds the horizon and plumb lines
- Auto straighten (Auto in the crop panel, or a double-click with the Straighten tool) now finds a sea or landscape horizon among waves and clouds, and levels buildings by where their verticals converge, so a photo shot upward is no longer turned by the lean of its walls. Measured on 113 photos straightened by hand in Lightroom Classic, it straightens 50 of them instead of 29, without making more of them worse.
- It turns a photo by at most 5° (before: 10°); only two of those photos needed more.

### Sidecar keywords stay searchable in other applications
- Saving an XMP sidecar wrote each keyword's path into `dc:subject`, so after any change, even a star rating, a photo keyworded `Places|Italy|Rome` listed `Places|Italy|Rome` there instead of `Places`, `Italy` and `Rome`, and a search for "Rome" in Lightroom, darktable, digiKam or another DAM no longer found it. Sidecars now get the names in `dc:subject` and the paths in `lr:hierarchicalSubject`, as Lightroom Classic writes them, and LightCraft reads them back as the same keywords. A sidecar written by an earlier version is put right the next time it is saved.

### A change that could only be partly taken back is saved and can be undone
- When a change made of several steps (such as deleting photos that sit in stacks) failed part-way and LightCraft could not put everything back, what it had changed stayed in the open library but was neither saved nor undoable, so a restart brought back the old state and Undo could not finish the job. Such a change is now saved as it stands, the error says it was only partly taken back, and Undo finishes taking it back once whatever stopped the rollback (such as a file that could not be moved back) is gone. While that remains, Undo reports it and keeps the rest of the change.

### Relative-date filters and smart albums follow the clock
- A current view or source count using “in the last” rules now refreshes when the session clock moves into a new minute, even when no catalog edit occurred. This fixes stale photos remaining in the grid and stale counts for direct or nested smart albums. Held views keep photos that expired until Refresh View while admitting photos that newly match; expiry itself does not create an undo step.

### The histogram's tonal zones adjust the Basic tones
- The histogram is a control surface again, as in Lightroom Classic: hovering one of its five zones (Blacks, Shadows, Exposure, Highlights, Whites) tints it and shows its name and value under the plot ("Exposure: +0.45 EV"). Dragging one sideways moves that control — the zone you pressed stays locked while the pointer crosses the others, Shift drags a tenth as far, and the whole drag is one undo step. Double-clicking a zone puts its control back to its default.

### Drag the parametric Tone Curve
- In the Tone Curve's parametric mode the graph is now drawn from the renderer's own curve, so it always matches the photo, and the line can be dragged: pressing it picks the region under the pointer (Highlights, Lights, Darks or Shadows) and moving up or down changes that slider, as one undo step. Hovering the line names the region first.
## 2026-10-24

### Virtual-copy numbering stops cleanly at its limit
- Creating a numbered virtual copy now reports when the `Copy N` sequence is exhausted, before any copies in a batch are created. An explicit name remains available even when the numeric sequence is full.

### A right-click while you carry photos opens no menu
- While you drag photos from the grid, a right-click opens no context menu, on an album, folder or keyword row in the sidebar or on any other row or thumbnail that has one. Before, the menu opened on the row the photos were over. The menu of a text field (Cut, Copy, Paste) is not held back.

### Adding photos that are already in an album no longer costs an undo step
- Add to Album and dragging photos to an album now leave the album, the undo history and Redo alone when every photo was in the album already. Before, they still recorded an undo step, so Redo was lost and Undo had a step that changed nothing. Photos the library no longer has (a selection kept after an Undo took them away) are also left out of a new album made from the selection, out of Add to Album, and out of the target album (B), which does nothing and says nothing when none of them is left, and counts only the photos it changed.

### Reorder rules and groups in the smart album editor
- Every rule and every group in the New / Edit Smart Album window has a grip (six dots) at the start of its row. Drag it to move the row: a line shows where it will land, the row's name follows the pointer, and Esc gives the drag up. Drop on a rule inside a group to put it in that group, beside the group's frame to take it out; drag a whole group to nest it in another. A group can't go inside itself or deeper than three levels: the pointer shows a not-allowed cursor and says why, and nothing moves. A group a move leaves empty goes away.
- With the keyboard, Tab to a grip and press ↑ or ↓ to move the row one place (at the end of a group it moves out of the group), → to move it into the group above it (or below it, if that is the one next to it) and ← to move it out of its group. The focus stays on the moved row's grip, and a screen reader says where the row is: "Rule 2 of 4: Rating is ≥ 3. Move with the arrow keys".
- OK saves the rules in the order shown, in one undo step like any other change to the rules.

### Lightroom catalog import keeps the settings of each history step
- Importing a Lightroom Classic catalog saves its history steps and snapshots in a recovery archive in the library. For catalogs from Lightroom Classic 13 and later, the archive kept each step's name and date but not its settings, because those versions store them compressed. They are now decoded and kept. A step whose settings can't be read is kept without them, with a warning, and the import goes on.
- When an archive with the history settings would be too big (over 32 MiB), it is now saved without them, with a warning, instead of not at all.

### Big libraries take less memory
- Photos whose develop settings are equal now hold them once in memory: every unedited JPEG, PNG or other rendered file, every raw on the same import look, and the equal history steps, versions and import looks of one photo. (A raw's unedited Kelvin settings carry its own as-shot white balance, so those share only with raws of the very same white balance.) On a test library of 100,000 photos, 90 % unedited JPEGs, 8 % raws with one as-shot white balance and 2 % edited, a photo takes about 2.8 kB where it took 4.4 kB (285 MB instead of 441 MB). Nothing changes on screen, and the library's files are byte for byte what they were, so earlier versions open them as before.
### An album caught in a loop is empty, and says so
- A smart album that tests another album, which tests it back (or that tests itself), used to show a share of its photos, and which photos depended on the album you asked about. Now every album on such a loop shows no photos, however you look at it: in the grid, in the count beside it in the sidebar, and in an Album rule of another smart album.
- The empty album says why instead of "No photos": "This album is in a loop, so it shows nothing", then the album it loops through and where to fix it (Edit Smart Album…). The row in the sidebar keeps its ⚠, and hovering it says the same.
- An album that only tests a looping album is not on the loop: it keeps working, and sees the looping album as empty (so an Album rule set to "isn't" that album matches every photo). Change the rules of one album on the loop and its albums hold their photos again.
- A library that already holds such a loop opens as before; only what the albums on it show changes.
## 2026-10-23

### AI Denoise works out of the box
- Turning on AI Denoise no longer asks for an ONNX model and a `denoise-model.json`: LightCraft's own built-in denoiser runs automatically. Installing a model of your own is optional (Settings ▸ AI Denoise ▸ Your own model); Stop using returns to the built-in one. The set-up prompt and its "resume after installing" flow are gone. See [AI Denoise](denoise.md).
- The built-in denoiser measures the photo's noise once, cleans the four colour planes together on variance-stabilised data (so colour blotches go too), and cleans harder, with a second pass, the noisier the photo is. Colour noise gets a wider pass of its own, and in heavy noise isolated specks are smoothed away. On a public raw with added noise it scores 3.7 to 10.4 dB higher than the noisy picture, the most at heavy noise, and keeps more fine texture there than before (heavy noise: 22 % of it against 20 %; extreme: 9 % against 7 %).

### Export subfolders stay inside the export folder
- An export subfolder (typed in the Export dialog, saved in a preset or passed to `export`) can no longer lead outside the chosen folder (issue #2571). `..` and `.` parts and a leading `/` are dropped, and `\` and `:` become `_`, so a shared preset with `../..` in its subfolder writes inside your folder instead of elsewhere on disk. Nested subfolders such as `Client/Jobs` still work.

### Place names always download into the settings folder
- Download Place Names (for Fill Location from GPS) always saves the GeoNames files in the settings folder (issue #2575). An agent or script driving LightCraft could name another folder and another server, and have that server's files written there; it is now refused. Each file is saved complete or not at all, and replaces whatever is in its place instead of writing through a link to somewhere else.

### Open or fold a whole branch of the sidebar
- Hold Option (Alt on Windows and Linux) and click a row's triangle in the left sidebar to open or fold that row and all the rows inside it, however many: a folder of albums with the folders in it, a folder of the library down to its last folder, a keyword with the keywords inside it, a year with its months. A plain click still opens or folds the one row.
- What you open or fold inside it afterwards holds for that row. A folder that appears inside it later is as the last Option-click on a row above it left the rest.
- In Local, Option-click folds everything inside the folder; opening opens the one folder (opening them all would read every folder inside from the disk).
- The sidebar's rows are not remembered between sessions, so a branch opened or folded this way starts again as the sidebar starts.
- For scripts: `ui.clickWidget` takes `alt: true` for this click.

### Videos in the grid are no longer sent to the image decoders
- A video in the library (an MP4 or MOV brought in from a Lightroom catalog) no longer asks the image decoders for a grid thumbnail (issue #2682). They can't read one, so each video failed with "unrecognised image format", showed a "!" and was tried again whenever the library changed, filling the log. Its cell now keeps the plain placeholder until LightCraft can show video frames. The background face search skips videos too, instead of failing on each one at every launch. A video is recognised by its type, by the format `VIDEO` that Lightroom catalogs give videos, or by its extension (`.mp4`, `.mov`, `.m4v`, `.avi`, `.mts`, `.m2ts`, `.3gp`, `.mkv`, `.webm`, `.wmv`, `.mpg`, `.mpeg`).
### Right-button drags no longer pick up photos in the grid
- Dragging with the right mouse button over a photo in the grid used to pick up the photos and, on a photo that wasn't selected, replace the selection with it. Now only the left button drags photos, and a right-button release while you are dragging photos no longer drops them on an album, folder or keyword. Right-click still opens the photo menu.

### A damaged GIF or BMP can no longer crash an import
- A GIF or BMP whose header claims an enormous picture (a file of a few dozen bytes can claim a billion pixels) is now refused with an error when importing or opening it (issue #2553). Before, LightCraft set aside memory for the whole picture, several gigabytes, and could close without warning, losing unsaved work. At import, a GIF or BMP picture larger than 4 megapixels now has its size read from the header instead of being decoded; smaller ones are still decoded, so a damaged file is caught then. A picture that is mostly blank (a run-length-encoded BMP that ends early, or a GIF whose first frame is smaller than the picture) still opens up to 4 megapixels; a larger one is refused, because opening it would still set aside memory for the whole picture.

### Merge previews after a failed one
- The HDR, Panorama and HDR Panorama dialogs make a new preview each time they open (issue #2708). After a preview had failed once, for example because a photo's file was missing, opening the dialog again with the same options showed neither a preview nor an error until an option was changed.

### Edits read from a sidecar are kept in range
- LightCraft edits read back from an XMP sidecar (Read Metadata from File, or at import) are now checked like presets and pasted settings: sliders and curves are kept in their ranges and the straighten angle within ±45° (issue #2555). A turned crop that reaches far past the photo is trimmed to the photo when it is shown or exported. Before, a damaged or hand-edited sidecar could set a crop that made a full-size export ask for trillions of pixels and close the app. Crops made with the crop tool are unchanged.

### Text boxes in Settings
- Esc in a text box of Settings (Copyright, Creator, the Auto Import album, the two External Editing boxes) gives the text back and stays in Settings; in the first three it used to save what was typed, and in all of them it closed the window. Those three now have the Cut / Copy / Paste menu too, and what is typed in Copyright or Creator is saved when another tab is clicked, where it used to be dropped.

### The histogram stays in view
- The histogram stays at the top of the Edit panel while its sliders scroll under it (issue #2679). It used to scroll away with them, so it was out of sight while using the sliders further down the panel.

### No maze pattern in noisy raws
- Flat areas of high-ISO raws, such as a dim wall or a blurred background, could show short horizontal and vertical strokes instead of grain, often orange and blue under warm light. Noise reduction made them stand out more, because it smooths the grain around them. The demosaic chose between a horizontal and a vertical guess at each pixel, and in a flat area the noise alone decided which. Where neither guess is clearly better it now blends the two, so the noise looks like grain. Edges are as sharp as before. Thumbnails and previews that LightCraft rendered from a raw are redrawn; the camera's own embedded preview, shown for an unedited raw until its render is ready, is unchanged.

### Tab leaves the name field in New Album, New Smart Album and the name prompts
- In New Album, New Smart Album, Save Metadata Preset and the other dialogs with one name field, the field has the keyboard focus when the dialog opens, and Tab now moves on to the check box, Cancel and OK (Shift+Tab goes back). Before, the field took the focus back every frame, so only Return and Esc got you out of it. Return still confirms and Esc still cancels.

### A thumbnail that can't be read is tried again only when its photo changes
- A file the grid can't draw (a damaged JPEG, a file the decoders can't read) was decoded again after every change to the library, even a change to another photo: face recognition and metadata reads at launch made each such file fail 20 to 40 times in a few minutes, one log warning each time (issue #2682). It is now tried again when that photo changes (Locate Missing File, Reload, an edit) or when the library can't say which photos changed. A photo whose file is missing, such as one on a drive that is unplugged, is still tried again at every change, so it comes back once the drive does.

### Foreign XMP metadata survives namespace-prefix collisions
- Saving a sidecar keeps another application's properties even when its namespace uses prefixes such as `lc` or `xmp`. Those foreign properties no longer become LightCraft settings or ratings when imported.

### The log can show every thumbnail and preview LightCraft asks for
- With `RUST_LOG=warn,lightcraft*=info,lightcraft_ui_egui::render=debug` (or `LIGHTCRAFT_LOG=debug`), the log has a line for each picture LightCraft asks for, with its file, and one for how it ended: drawn, or dropped and why. Before, only failures were logged, so the log couldn't tell a file asked for 37 times from one asked for once and failing inside (issue #2682). The usual log is unchanged. See [Get help with a problem](user/troubleshooting/get-help.md).

### Find Missing Photos finds the files of a library made on Windows
- A library made on Windows records its originals with Windows paths. Opened on macOS or Linux, its photos are missing until relinked, and Find Missing Photos found them only by their content, so it missed every photo it had no fingerprint for (such as photos brought in from a Lightroom catalog) or that had been edited since, even in a folder holding every file under the same name. It now matches them by name as it does any other photo: the name after the last `/` or `\`, in any letter case, checked against the size when the library has one. Several files of that name are still reported rather than guessed, and undo puts back the paths as they were.

### Auto straighten leaves straight photos alone
- Auto straighten (Auto in the crop panel, or a double-click with the Straighten tool) no longer turns a photo by more than 10°, and acts only when at least three lines agree. Before, it often turned photos that were straight: the edges of wooden planks, a branch or a bird's wing were taken for the horizon, sometimes for a 25° turn.
- When it finds no horizon or vertical lines, it says so instead of doing nothing without a word.

### PSD and PSB metadata stays available
- LightCraft now imports PSD and PSB files with EXIF and XMP image resources. Capture dates, GPS and descriptive fields stay available in All Metadata; PSD edit copies keep their capture date. Original exports with Remove Location Info enabled are refused when a PSD or PSB embeds GPS, since LightCraft cannot strip metadata from a byte-for-byte original copy.

### Quitting on macOS leaves no lock note
- Quitting LightCraft on macOS no longer leaves `catalog.lock.owner` in the library folder. The note, which names the program that has the library open, stayed behind after Quit and the window's close button, pointing at a process that no longer existed. The library's lock is now released as soon as everything is saved, as it already was on the other systems.

### Asking for the missing photos no longer freezes the window
- `library.missing` (the control channel and `mcp --connect`) looked at every photo's file on the thread that draws the window, so on a library of hundreds of thousands of photos on a network share the app stopped answering for minutes. The files are now checked in the background: a "Missing Photos" row in the activity stack counts them and its ✕ stops the check, and the request is answered with the same list when the check ends. A second request meanwhile shares the running check. A caller that stops waiting (the control server gives a request 60 s) gets the answer of that check when it asks again within ten minutes, instead of another walk of the share, as long as the photos have not changed since; otherwise the files are checked again. If photos change while the files are being checked (an import adds some, others are removed, moved to Recently Deleted or relinked), the answer leaves out the photos that no longer apply, a photo added meanwhile is not part of that check, and the answer is not kept for a later request.

### Choose where a Lightroom catalog goes
- File ▸ Import Lightroom Catalog… now asks first: merge the catalog's photos, collections and edits into the library open now, or create a new library for them, named after the catalog and placed next to the open library (both can be changed). LightCraft opens the new library, then imports the catalog into it. Cancel does nothing. Open Library… on a Lightroom catalog goes through the same choice.
- To import as before without the question, choose Settings ▸ General ▸ When importing a Lightroom catalog ▸ Always merge into the open library, or tick Don't ask again in the window. Ask where to import it brings the question back.

### Choose which library opens at launch
- Settings ▸ General ▸ **At launch**: *Open the last library* (as before) or *Ask me*. With *Ask me*, LightCraft starts with a window listing your recent libraries: each one's name, the folder it is in and when you last opened it. One that is gone (moved, renamed, on a disconnected drive), can't be read or no longer holds a library is greyed out with the reason. Each one is checked in the background, showing *Checking…* until it answers (and that the drive isn't answering after 5 s), so the list never waits on a network share that is offline or a disk that has to wake up; File ▸ Open Recent Library uses the same answers (it greys out only libraries that are gone). Making the list only looks: it never locks or writes anything in your libraries, so one that another program has open is reported, with who has it, when you press **Open**, and the window stays. The last library is selected; **Open** (or Return, or a double-click) opens it, **Open Another…** asks for a folder, **New Library…** makes one, **Quit** (or Esc) quits. ↑ and ↓ move through the list.
- Holding Alt (Option on a Mac) as the window appears shows the same list once, over the library that opened: open another one from it, or press Esc to keep working where you were. On a Mac, an Option key held from before LightCraft starts is only noticed once it changes, so press it as the window appears.
- `--library` and `LIGHTCRAFT_LIBRARY` still decide the library when given, and `lightcraft-cli` never asks.
- File ▸ Open Recent Library ▸ **Remove from List** forgets one library, and the launch window's **Remove from List** does the same. Only the entry goes: the library and its photos stay where they are. Agents use `app.recentLibraries {remove: path}`; its list now also says when each library was last opened (`lastOpened`).
- Photos dropped on the window while the list (or the window of a library that couldn't open) is up wait for the library you open and are imported into it, as files given on the command line are; presets dropped then are refused with a note, since they belong to a library.

### Editing a smart album made from an album keeps the album
- A smart album saved from the view of an album stays limited to that album when you edit its rules and press OK. It used to match the whole library afterwards, because the rules dialog has no album field and replaced the album along with the rules.
### Drag photos from the filmstrip
- You can now drag a photo from the filmstrip onto the sidebar, as you can from the grid: onto an album, a folder or a keyword. Dragging a selected photo takes the whole selection; dragging one that isn't selected takes just that photo and selects it. In the Compare view, a photo that isn't selected is dragged alone and the selection, the active photo and the two photos on screen stay as they were. Clicking a filmstrip photo works as before: outside Compare it selects the photo, and in Compare a plain click puts the photo into the active side.
### Dropping photos on a folder or album that shares its name
- When photos are dragged onto a Folders row and another folder has the same name (two folders called `Home` on different disks), the label at the pointer, the Move Photos question and the message afterwards name the folder it is in, for example `Home (/Volumes/Archive/Photos)`, so you can tell which one you are about to move them into. Long parent paths keep their last names behind `…/`, unless that would read like another folder's path of the same name (a mirror on another disk): then the whole path is shown. A name that nothing else uses stays as it was, except that a network share's row is now named as the Folders list shows it (`photos on tokyo`) instead of by the last part of its mount path.
- Photos dropped on an album that shares its name with an album in another folder say so too (`Garden (Travel 2026)`). Two albums with the same name in the same place have nothing to tell them apart by and keep the plain name.

### Panel layout messages, face recognition prompts and the second window's title in your language
- The messages shown when a panel layout cannot be restored or a panel move is not applied, the face recognition prompts (the banner and the name box's offer, with their buttons), the "Face recognition is on" and "is installed" messages, and the title of the second window are now in the interface language in all 17 languages. They stayed in English before. So did "The download failed", shown under a denoise or face recognition model's download when the download gives no reason.

## 2026-10-22

### The crash log moved to the settings folder
- The desktop app keeps `lightcraft-panics.log` in its settings folder now, next to `logs/`, instead of the system temp folder (issue #2572). On Linux and FreeBSD every user shares that folder, so someone else could create the file first to read what LightCraft wrote there, or plant a link that made it write into another file. A `--memory` session, `LIGHTCRAFT_NO_PREFS` and an empty `LIGHTCRAFT_CONFIG_DIR` keep no crash log; panics still go to standard error.
- An empty or relative `HOME`, `APPDATA` or `XDG_CONFIG_HOME` no longer puts the settings folder (and the crash log and logs in it) under the folder LightCraft was started from: it is ignored (`XDG_CONFIG_HOME` then gives way to `HOME`), and with no usable one there is no settings folder: panics then go to standard error only.

### Exports don't create a photo's sidecar
- Saving an export, a preset or any other file as `IMG_1.xmp` or `IMG_1.jpg.xmp` in the folder of the library photo `IMG_1.jpg` is now refused when no sidecar is there yet, as writing over an existing one already was. The library would have read the new file back as that photo's edits.

### Dodge and burn with the brush on the photo itself
- With the mask overlay hidden (O, View ▸ Show Mask Overlay or the eye beside Masks, or after a mask slider hid it), the brush stroke you are painting is no longer drawn in the overlay colour while you hold the button, so the photo stays visible as you dodge and burn (issue #2549). The stroke's effect still appears when you let go. With the overlay shown, the stroke is tinted as before; a colour overlay at opacity 0 leaves it untinted too.

### 可靠性
- Opening a library no longer writes through a link left at the lock's owner note (`catalog.lock.owner`): the link is removed and a new note made in its place, so the file it pointed to is never changed (as for the catalog's temporary files, issue #1502).

### Keys reach text fields and the shortcut editor on macOS
- While a text field has focus, the native menu now lets go of the keys the field needs (`G`, the digits `0`–`9`, `P`, `U` and the like), and while Keyboard Shortcuts is recording a key it lets go of all of them (⌘, and ⌘Q in the LightCraft menu too), except the system's own items (Hide LightCraft ⌘H, Hide Others ⌥⌘H, Close Window ⌘W and Minimize ⌘M) and the two keys of the Help menu (⌘/ and F1). Before, the menu item kept its key on macOS, so the key could still run the menu command instead of reaching the field or the editor. The keys come back on the menu items when the field loses focus or recording ends; the menu's order, checkmarks and enabled state are unchanged.

### Find the grid shortcut in View
- Photo Grid and Square Grid now show the grid-cycle shortcut (G by default) in the View menu. The hints follow shortcut changes; clicking a menu row still selects that grid (issue #2500).

### GPX track logs read escaped values correctly
- Coordinates, elevations and times in a GPX track can contain XML character references such as `&#53;`. LightCraft now decodes those characters before parsing values, reports malformed or undeclared references as an error, and keeps CDATA literal. Auto-Tag places photos at the track position represented by their capture time.

## 2026-10-21

### Settings window
- Settings is one size on every tab and stays where it is as you go through them; before, each tab made its own size and the tabs moved under the pointer. The tabs stay in place while a long page scrolls (in a very short LightCraft window, where the page has too little room to scroll by itself, the tabs and the page scroll together), a page that goes on below shows a scroll handle without the pointer on it, and each page remembers where it was scrolled to, also when Settings is closed and opened again.
- Nothing in Settings runs off the side any more. A row with more choices than fit (the languages on General) wraps onto further lines and a long label wraps in its column, where both used to widen the window: in a small LightCraft window the labels and the Close button of General ended up off screen.
- The Slideshow tab is one column like the other tabs, with the slide preview first, instead of a column beside the preview that made Settings much wider on that tab. The preview stays above the page while it scrolls, so pointing at a template further down still shows it there (in a very short window it scrolls with the page instead). Pointing at a template no longer pushes its rows out from under the pointer, and the Export buttons wrap.
- A long folder (General ▸ Library ▸ Location, the folder Auto Import watches, the smart previews folder, a monitor profile's file) is shortened to its last folders ("…/Pictures/Library") on one line; rest the pointer on it for the whole path.
### One star rating control
- The stars in the bottom bar, the Info panel and the filter bar are now one shared control, and the badges on grid cells, filmstrip thumbnails and the Compare caption use the same drawing. Hovering a star in the filter bar now previews the rating like the others do, and with a star focused (Tab), ← and → lower and raise the rating.
### Progress looks the same everywhere
- Download, scan, denoise and activity progress now use one bar that fills the width it is given, with its text on it, and a gentle sweep while the amount of work isn't known yet. Waits that only said "Selecting…", "Waiting to start…" or "Installing…" now show a small turning arc beside the text, and a thumbnail still being made shows a quiet placeholder that fits the theme in the grid, the filmstrip and Compare. Screen readers hear a progress indicator with its percentage.
### Menu names that say what they are
- Switches in the menus are named for what they show, with the check mark saying whether it is on: Filmstrip ✓, Focus Point ✓, Clipping ✓, Photo Counts ✓, Mask Overlay ✓ instead of Show Focus Point ✓. No two commands share a name any more: View ▸ Detail is now Detail View (the Edit section Detail keeps its name), Window ▸ Edit is Edit Panel, and Compare Before and After is Before/After Side by Side, next to Split and Top/Bottom.
- The preview cache command has one name, Discard Preview Cache, in File ▸ Previews and in the toast that confirms it. Keyboard shortcuts are unchanged.
### Dropping files shows what will happen
- While files are dragged over the window, it dims and a card says what dropping will do: review the photos and folders for import, import the presets, or open the face model. If a dialog is open, the card asks you to close it first, and a drop is refused with a message instead of replacing the dialog. The same goes while an import is running, and in the web version.
- The import review of a finished scan (a drop, or File ▸ Import) no longer replaces a dialog you opened in the meantime; it opens as soon as that dialog is closed.
- Photos and folders dropped on the window now open the same import review as File ▸ Import, so you pick add, copy or move, the destination and a preset before anything is imported. Settings ▸ Import ▸ "Import dropped files without review" brings back the old behaviour of importing at once.
- In the web version, a dropped file the browser can't read, or that can't be imported, now shows a message instead of failing silently.
- For scripts: `ui.dropFiles` hovers files over the window or drops them, as the operating system does.
### Counting many smart albums is faster
- Counting every smart album at once (the numbers in the Albums list, and the `albums.list` command) now works out an album that other smart albums test (“album is …”) once for the whole library, instead of again for every album that tests it. On a synthetic library of 312,000 photos with 77 smart albums, 51 of them testing one shared album, the full count took about 14 s instead of about 23 s on a heavily loaded machine; the rest is the text rules of the albums themselves. The counts are the same as before, including for albums that loop through each other.

### Cleaner thumbnails in the grid
- With Settings ▸ Interface ▸ Grid ▸ Ratings & flags set to Stars on hover (the default, which used to read "When rated or hovered"), a photo now shows its stars and its edited mark only while the pointer is on it or it is selected. Before, every rated photo wore the badge bar, which in a mostly rated library made it look like Always. Pick and reject flags and colour labels stay on every thumbnail. Always and Never work as before.

### Searching a big library keeps up with your typing
- Typing in the library search stalls less on a library of hundreds of thousands of photos. The search used to lower-case a photo's file name, title, caption, camera, lens, location, format, every keyword and the names of the people on its faces again for each photo and each letter you typed. It now keeps that text, makes it the first time you search, and keeps it up to date as you edit titles, captions, keywords, people and file names. Smart albums with a Text rule keep their own text the same way, made the first time such an album is counted or shown. Which photos match is unchanged. On a test library of 312 000 photos, finding the photos for a word took about 50 ms where it took 120 to 160 ms. The first search makes the text, which takes a fraction of a second and about 32 MB of memory at that size; a Text rule's text is another 33 MB. Searches with `camera:`, `lens:` or `name:` gain less (about 70 ms became about 60 ms).
### Selection rings you can see in the light themes
- The active photo's white outline vanished on Silver and Paper's light grid, and told the active photo from the other selected ones by lightness alone. Now the active photo has a heavier ring (3 pt, with a thin line against the photo so it also shows on a white one) and the other selected photos a lighter one (1.5 pt), in colours each theme picks to stand out from its grid. The filmstrip rings its photos the same way, and so do Compare, Reference and Survey (where the ring is the only sign of the active photo) and the People view's chosen person.
### Smart albums open and count faster on large libraries
- A smart album that tests another smart album and also a file path or other text (for example "in Rejects, and the path contains …") now checks the quick rules first and the slow ones last, so most photos are ruled out before the other album is asked about them. The photos in the album and their order are the same, and the rules still show in the order you wrote them. (A library whose smart albums test each other in a circle, which LightCraft doesn't let you make, or test each other 32 deep, keeps testing the rules as written.) On a 312,000-photo test library, opening 51 such albums in turn went from about 19 s to about 5.8 s (about 377 ms to 113 ms each; a busy machine, so rough numbers).
### A count never covers a name in the sidebar
- In the left panel, the count of a deeply indented row (a folder, keyword or album) no longer prints over its icon and name when the panel is narrow. It follows the name, wholly past the panel's edge, and scrolling sideways reaches it; so does the colour dot of a labelled folder. A row with room for its name keeps its count at the edge, as before.

### Dialog buttons say what they do
- The confirm button in dialogs now names its action instead of "OK": Create for a new album, smart album, folder or preset, Rename for photos, albums, keywords, people and presets, Create Stacks for Auto-Stack, Change Time for Capture Time, Copy and Paste for settings, and Export 12 Photos in the Export dialog. Rename Photos now explains what its Tags button lists and what happens on disk, instead of pointing at the button. Contact Sheet, Auto-Stack and Slideshow Export no longer say "1 photos" or "1 stacks". The Import review's Move button counts photos that are in Recently Deleted apart, since they are restored and their files stay where they are: "Move 2 Photos · Restore 1 Photo".

### The same marks on every thumbnail
- The filmstrip's thumbnails now carry what the grid's do: a virtual copy has its "Copy N" tag, so a copy and its master tell apart; the stack badge can be clicked to expand or collapse the stack, with the same tooltip (now translated); the colour label is a dot, and the grid's photo-shaped placeholder stands in until the picture is drawn.
- A thumbnail that can't be drawn shows a warning icon instead of a bare "!". Hover it to read why, and where to go: right-click ▸ Locate Missing File… when the original is gone, Reload from Disk otherwise.
- In the Photo Grid a colour label is no longer a tinted band over the bottom of the picture; it is the dot in the row of marks, as in the Square Grid and the filmstrip.
- On a narrow thumbnail (a portrait photo at the smallest size) the marks no longer run over the photo's edge: the copy tag drops its name, the edited mark goes, five stars become one star and the number, and what still doesn't fit is left out; the stack badge sheds its icon and then the "1/" of "1/12". Nothing is painted outside the photo. The Preview pill sits above the marks on the filmstrip too, and steps aside for the stack badge. In the Photo Grid, which has no tinted surround, the label dot is kept before the stars on a narrow photo and stays when ratings and flags are turned off.
- The filmstrip now dims rejected photos as the grid does, and in the grid the dim sits under the marks, so the red reject flag stays clear. Right-clicking the stack badge opens the photo's menu.
- Screen readers say "rating 3 of 5" in every language, instead of building "stars" from an English plural.

### Find photos whose file is in the library twice
- Smart albums and the library filter have a new rule, File ▸ Same Content as Another Photo. It finds the photos whose file has the same content as another photo's, under another name or in another folder, such as a copy made with Photo ▸ Duplicate. Virtual copies don't count, and neither do photos in Recently Deleted or only browsed in Local. An album with the rule keeps its count up to date as copies are deleted, restored or removed.
- The rule needs the library to have recorded each file's content. Photos added by an import have it; photos taken over from a Lightroom catalog don't until you run Photo ▸ Reload from Disk on them, so they match nothing until then, even when their files are identical.

### Menus that fit the screen
- The View menu is down from 63 rows to 36, so it opens without scrolling on a laptop's menu bar. Its overlays, before/after and slideshow items sit in submenus: Loupe Overlay, Before/After, Mask Overlay (every overlay mode and colour, with the current one checked), Crop Overlay and Slideshow.
- The panel toggles (My Photos Panel, Right Panel, Sidebar Sections, Photo Counts, Filmstrip, Histogram, Navigator) moved to the Window menu. Photo ▸ Metadata gathers the metadata commands, including Metadata Preset, Save Metadata to File and Detect Faces.
- File no longer lists Discard Preview Cache twice (it is one command), View no longer lists Choose and Layout Image twice, and every command has a fixed place instead of sitting in a pile at the end of its menu.
- Keyboard shortcuts are unchanged.
### HDR 与全景合并的重采样更锐利
- 合并照片（HDR 和全景）时改用更锐利的滤镜重采样（由双线性改为 Lanczos-3）。过去将照片移动半个像素，会损失三分之一最精细的细节；现在能保留大部分细节，并且在裁剪高光等锐利边缘周围不会出现光晕。

### 滚动经过编辑滑块
- 指针离开已选中的滑块后，便不再用垂直滚轮调整它（issue #1355），即使指针在两次屏幕更新之间离开又返回也是如此。再次在滑块上滚动时，现在会滚动面板，而不会意外更改照片。再次点按或拖动滑块，即可用垂直滚轮调整；键盘方向键调整和正在进行的拖动仍然有效。用 Tab 键切换到的滑块响应方向键，但不响应滚轮：点按后才能滚动调整。横向滚动仍可调整指针下方的滑块，无需先选中它。

### 双指缩放不再于每一级都重新渲染照片
- 在放大视图中双指缩放时，适合窗口视图的渲染尺寸会保持不变，直到手势停止，此前渲染尺寸和窗口已是如此处理。过去，缩放的每一帧都会请求一次新尺寸的完整渲染。

### 富士镜头校正与相机一致
- X-T4 的 RAW 现在按相机的方式读取镜头自带的畸变和暗角表。过去，许多用变焦镜头拍摄的照片完全没有畸变校正（在检查过的 XF16-55 和 XF70-300 照片中超过一半），而且边角比相机 JPEG 最多亮 6.5 %。现在，校正后的照片与相机的取景一致。其他数据表含九个节点的近期富士机身也按同样方式读取，但只对 X-T4 做过实测。图库下次显示缩略图时会重新绘制。

### 参考视图的可靠性
- 按 Esc 现在会从参考视图回到详细视图，不会改变活动照片及其编辑；再按一次Esc 返回网格。对话框、工具或关灯模式仍会优先响应 Esc。
- 打开或创建其他图库时会清除固定的参考照片。照片 ID 只属于一个目录；固定的照片不会再悄悄变成另一个图库中编号相同的照片。
- 无法固定缺失或最近删除的照片。删除已固定的参考照片后，会停止显示它；重新进入参考视图时会选择一张现有照片，恢复被删除的照片后又可以固定它。在“最近删除”中，“设为参考照片”显示为灰色，被拒绝时会提示先恢复照片。
- 从参考视图切换图库时，会转到网格，而不是空的参考画布。切换被拒绝或失败时，参考照片和对比的两张照片都会保留。
- `photo.setReference` 会拒绝不是照片 ID 的 `id`（字符串、负数或小数），而不是固定活动照片；只有缺少 `id` 或其为 null 时才表示活动照片。

### Edit Capture Time leaves a capture time it can't read as it was
- A capture time that is cut short, has seconds that aren't digits or has text after it (a Lightroom catalog's capture time is copied as it is) is no longer shifted into a clean-looking wrong time: Edit Capture Time leaves the photo as it was and says so, and its preview says the photo's time can't be read instead of previewing a wrong one. `photo.setCaptureTime` counts those photos as `unreadable`. Set date & time still repairs such a photo selected on its own; with other photos selected it says why it can't move them by the same amount. When the dialog can't make a change (a time that isn't a date, a shift past year 9999), it now says why and stays open, instead of closing.

### Month names in folder and file name templates
- Date templates take the month by name: `%B` gives January, `%b` gives Jan. Import ▸ Folders ▸ Custom template… `{date:%Y}/{date:%B}` files photos into 2026/January, 2026/February…, the layout many existing libraries already use. The names are English in every interface language, so folders don't change when the language does. Rename Photos and export file names take them too.

## 2026-10-20

### Windows: photos follow the monitor's colour profile
- On Windows, photos are now shown through the colour profile Windows assigns to the monitor the window is on (Settings ▸ System ▸ Display ▸ Color profile, Color Management, or a calibrator's profile), while no monitor profile is chosen in Settings ▸ Display. Before, they were shown as sRGB, so a wide-gamut monitor showed them oversaturated and a calibration was ignored unless you picked the profile by hand. Moving the window to another monitor, or changing the profile in Windows, is followed within about a second.
- While Windows manages colour itself (HDR on, or Auto Color Management on Windows 11), photos stay sRGB: Windows converts them for the monitor then. Settings ▸ Display ▸ **Use Screen Profile** goes back to this after choosing a profile by hand. See [display profiles](display-profiles.md).

### 智能相册检查“文件路径”规则更快
- 智能相册的“文件路径”规则（包含、不包含、是、不是、开头为、结尾为、为空、不为空）不再为每张照片生成新文本。在含 312,000 张照片的模拟图库中，“包含”或“不包含”规则每轮约需 17 毫秒，而过去约为 62 毫秒，快了约 3.5 倍，匹配的照片不变；其中约 6 毫秒只是读取路径。含有 A–Z 以外字母的路径和规则文本仍按原来的方式比较。
## 2026-10-19

### 在 DirectX 12 上使用 NVIDIA GTX 10 系列显卡进行 AI 降噪
- 在 NVIDIA GeForce GTX 1070 上，通过 DirectX 12（Windows 默认）用 GPU 进行的 AI 降噪，结果重新与CPU 一致。此前驱动程序错误执行了降噪网络的输出写入，导致每隔一个像素的颜色通道发生偏移，降噪后的照片出错却没有任何报错。Vulkan 不受影响。

### 放大后“修改前”标签始终可见
- 放大时，“修改前”标签（\ 键或修改前视图）现在固定在画布一角，不再随照片的边角移出屏幕（issue #2267）。

### 对已是最新的文件夹使用“同步文件夹”
- 扫描后如果没有需要导入、重新链接、移除或读取的内容，“同步文件夹”对话框会提示图库与该文件夹已一致，并且只有一个“关闭”按钮。过去会显示四个灰色选项，其中两个仍然勾选，还有一个“同步”按钮，启动后却无事可做。跳过的文件（已在图库其他位置，或无法读取）仍会列出。

### 逐个恢复隐藏的本地位置
- 从“本地”中移除多个位置后，“显示 N 个隐藏位置”现在会列出它们，可以逐个恢复（也可使用“全部恢复”）。过去该行会一次恢复所有隐藏位置（issue #2114）。

### Rating in a filtered view keeps your place
- When a filter shows only one-star photos and you take the star off a photo, it leaves the view and the photo after it is now selected, so you carry on from where you were (issue #2312). The same goes for flags and colour labels, in Picks and in smart albums. Before, the photo stayed selected although the grid no longer showed it, and → or Auto Advance jumped back to the first photo of the view. With Auto Advance on, or with Shift+0–5, you land on the photo after it: no photo is skipped.

## 2026-10-18

### Lightroom HDR 和全景合并照片的缩略图一秒内完成
- 由 Lightroom 合并的 DNG（HDR、全景、HDR 全景），其网格和胶片窗格缩略图现在使用Lightroom 保存在文件内的 RAW 图像小副本（256 至 2048 px）来处理，而不是整个合并图像。一张 23836 ×7078 无人机全景的 512 px 缩略图过去需要 38 秒，现在约一秒，外观不变；你的编辑仍然有效。大于最大副本的放大视图预览、1:1 视图和导出仍会读取完整图像。

### 减少 Lightroom RAW 的“未导入”误报
- 导入带有 Lightroom XMP 附属文件的 RAW 时，不再把 Lightroom 只供自己使用的设置列为未导入的调整：`CompatibleVersion`、相机和镜头配置文件校验和、镜头配置文件的名称、文件和设置、裁剪的“限制到图像”选项，以及处于默认值 100 % 的镜头配置文件强度。过去，RAW 的附属文件会对每张照片列出所有这些设置。LightCraft 确实不应用的设置（例如 `Look`）仍会报告。

### 根据 GPS 填写位置：城市不再填成邻近城镇
- 离线地名数据只列出人口 15,000 以上的城镇，因此在较小城镇拍摄的照片，城市会填成最近的较大城镇，有时属于另一个市（issue #2242）。“填写位置”的工具提示和命令帮助现在会说明这一点，并且 `metadata.reverseGeocode` 支持 `maxDistance`（米）：超出该距离时，城市留空（省和国家仍会填写），并在回复中以 `nearestCity` 给出找到的城镇。

### 无法保存的预设不再悄悄丢失
- 当 presets.json 无法写入时（磁盘已满或超出浏览器保存配额），新建或更改的预设现在与其他更改一样计为未保存：顶栏会发出警告、自动重试保存，退出前也会询问（issue #2266）。过去，失败只会写入日志，预设可能在毫无警告的情况下丢失。

### 纵向裁剪比例保持纵向
- 裁剪比例不再翻转为照片的方向（issue #2253）：用 X 将裁剪转为纵向后，选择其他比例（4 × 5、2 × 3…）仍保持纵向，与 Lightroom 一致；高度大于宽度的自定义比例会得到纵向裁剪。

## 2026-10-17

### Short Epson and Mamiya raws are refused
- An Epson ERF or Mamiya MEF whose raw strip runs past the end of the file is now an error on import (issue #2119). Before, the header probe trusted the declared strip length and sized its sample buffer from it, so a few KB of file could make it allocate gigabytes.

## 2026-10-16

### Nikon D750, D780 and D90 colour profiles from one library
- Raws from the Nikon D750, D780 and D90 now start from a built-in colour profile, made with `lightcraft-cli calibrate` from about 300 photos per camera (about 100 for the D90, all shot with the Standard Picture Control), with the camera's tone curve. Colours that one photo shows only a little of, and shadows you push up, keep the camera's colour instead of whatever that photo's own fit learned.

### Dark raws keep their camera's colour and tone
- A raw whose camera JPEG is too dark (or too colourless) to fit a look to no longer drops its camera profile's colour for the dull neutral fallback: it keeps the profile's colour, with the JPEG's tone curve when one fits, else the default tone curve. Photos of profiled cameras that were underexposed and pushed back up keep their colour: on NIKON D780 frames 3.7 EV under with a local profile, from about 40% of the properly exposed frame's colourfulness to about 95%.
- `lightcraft-cli calibrate` now also learns the camera's tone curve from all the photos it reads, and a profile made with it carries the curve. A photo of that camera follows its own JPEG's curve as far as that JPEG shows it and the camera's curve beyond, so an underexposed shot pushed back up matches a properly exposed one in brightness instead of coming out 4–7 L* darker. Profiles made before keep working; refit them to get the curve.

### “同步文件夹”会显示正在列出文件夹内容
- 含有数万张照片的文件夹，尤其是位于网络共享上的，可能需要几分钟才能列完，然后“同步文件夹”才开始检查照片。过去，活动列表中的这一行会一直停在“0 / 64085”，进度条空着，好像已经停住。现在它会显示目前已列出多少文件夹和文件，进度条会自行移动，随后再统计已检查的照片。对话框也显示同样的内容。
- 点按该行的 × 现在也能停止列出过程，而不只是之后的检查。

### 导入大型图库时照片网格能跟上进度
- 向大型图库导入照片时，网格会在每一批到达时直接加入，而不再重新读取视图中的每张照片：约 180,000 张照片时，每批会让窗口卡顿十分之一秒，并在整个导入过程中反复发生。更改单张照片的拍摄时间或裁剪也更快了。

### Menu paths without boxes
- Messages that name a menu path, such as "View → Clear Filters to see all" or the External Editing help in Settings, showed a box between the menu names: the interface font has no glyph for the small triangle used there (issue #1950). They use → now, as the translations already did, and so do these notes. The remove mark of each filter under "+N more" was a box too; it is an × now.

## 2026-10-15

### 照片合并中每张照片只使用一次
- 多次指定同一张照片的合并（通过控制通道、MCP 或 CLI 的 `ids`），现在只会合并该照片一次（issue #1947）。将一张照片指定三次，不会再与自身“合并”；重复的长列表也不会为每一项重新解码照片。

### “限制裁剪”会收紧你看到的裁剪
- 几何 → 限制裁剪 现在会更改裁剪本身，与 Lightroom 一致（issue #1927）。勾选它，或在勾选时移动几何滑块、使用 Upright 或镜头校正，都会以中心为基准缩小裁剪，直到校正产生的空白边角消失，裁剪工具也会显示收紧后的裁剪。过去，它只在裁剪工具之外显示照片时生效，因此在该复选框所在的裁剪面板中，看起来毫无变化。你手动绘制的裁剪会按原样保留，取消勾选后仍保留收紧后的裁剪。

### Web：备份不会遗漏未保存的更改
- 在浏览器版本中，当保存持续失败时（保存已满或被清除），文件 → 备份图库… 不再报告成功：备份复制的是已保存的图库，因此会遗漏无法保存的更改（issue #1508）。现在它会拒绝开始，并说明有多少更改未保存及其原因。每次更改时，LightCraft 都会重试保存；等所有内容都已保存后再备份。

### Web：不打开无法读取的图库
- 在浏览器版本中，启动时存在但无法读取的图库文件不再被当作缺失的文件（issue #1507）。过去 LightCraft 会在缺少该文件的情况下打开图库，显示不完整的目录，下次保存时还会覆盖已保存的副本。现在它不会打开图库，也不保存任何内容，并说明哪个文件无法读取；请重新加载页面再试。
## 2026-10-14

### 名称无法解析时，模型下载会超时
- 当服务器名称在连接超时时间内无法解析时，模型下载（AI 降噪、人脸、SAM）会放弃，取消操作也能停止仍在查询名称的下载（issue #1532）。过去，查询会一直阻塞，没有时间限制，而且服务器的每个地址都会各自占用完整的连接超时时间。

### Sony A7CR 畸变校正

- 畸变校正为“自动”或强制“自动”的全画幅 3:2 拜耳 A7CR RAW，现在使用其内嵌的畸变表。校正后的渲染更接近相机 JPEG 的几何形状。设为“关闭”的文件保持原有几何形状。APS-C、长宽比裁剪和无损 M/S 仍不包括在内。
- 该变形还提供了 PR #1586 中镜头对齐的相机外观拟合所需的几何数据。配对代码是单独的更改。详情和数值验证见 `docs/sony-lens-corrections.md`。

### Lightroom 径向蒙版作用于正确的一侧
- 从 Lightroom Classic 导入的径向蒙版（目录导入、XMP 附属文件、DNG 内的编辑和预设）现在与 Lightroom 一样在圆内生效，而不是在圆外（issue #1815）。在 Lightroom 中反转的蒙版保持反转，较旧的径向滤镜保留其“效果在外部/反转蒙版”设置。在此之前导入的照片保留原有蒙版：照片 → 从文件读取元数据 会重新读取附属文件中的蒙版。

### 在相册中删除只会从相册移除
- 在相册中，Delete 键现在会将所选照片移出相册，与 Lightroom 一致。过去它会将照片移到“最近删除”，因此照片也会从所在文件夹的视图中消失（issue #1805）。现在它们会留在图库和各自的文件夹中；编辑 → 撤销 可将它们放回相册。照片 → 从相册中移除 的作用相同，现在也会显示该按键。要在相册中从图库删除照片，请使用 照片 → 删除照片，或右键点按 → 删除照片。在智能相册中，Delete 键不起作用：显示哪些照片由其规则决定。

### 打开本地文件夹会选中一张照片
- 显示本地文件夹时，现在会将其中第一张照片设为活动照片，与相册和其他来源一致（issue#1447）；如果文件夹中包含你原来的照片，则保留它。过去，上一个视图的照片仍为活动照片：照片网格没有标记任何照片，而详细视图、直方图和照片信息显示的是不在该文件夹中的照片。

### Nikon Z 6II、Z 8 和 D5300 颜色配置文件
- Nikon Z 6II、Z 8 和 D5300 的 RAW 现在以颜色配置文件为起点，该文件由每款相机的数百张照片生成，方法与Sony 和富士的配置文件相同，而不再单独拟合每张照片的颜色。照片中只少量出现的颜色现在更接近相机的 JPEG。

### 经镜头校正的 RAW 颜色更接近相机
- 有些相机会对自己的 JPEG 进行镜头畸变校正（开启该设置的松下和富士相机，以及Sony A7R IVA），其 RAW 的初始颜色现在更接近相机。此前，初始外观是对照一张在边缘附近与 RAW 不对齐的 JPEG 拟合的。已导入的照片会在重新构建预览时应用此改进。

### 移动光源的 HDR 合并，以及一次处理多组包围曝光
- 在包围曝光的各张照片之间移动的星星、月亮或灯光（三脚架上的夜景包围曝光），不再于中间那张照片裁剪高光之处留下黑洞。使用去伪影时，暗色天空中来自最亮照片的重影现在也会移除。
- 照片 → 照片合并 → 对每组包围曝光进行 HDR 合并，会用上次的 HDR 设置依次合并所选照片中的每一组包围曝光：每个堆叠，以及拍摄间隔不到一秒且曝光不同的照片。命令行用法：`lightcraft-cli merge hdr-batch FOLDER`。
- 合并所用内存减少约四分之一：三张 67 MP 的 RAW 需要 3.8 GB，而不是 4.8 GB。

### 网络共享恢复后，XMP 附属文件会补写更新
- 开启自动写入 XMP 时，如果照片所在文件夹无法写入（网络共享断开、文件夹变为只读），过去编辑只会写入图库并在日志中记一行，附属文件因此落后于编辑。现在 LightCraft 会提示一次附属文件正在等待，在文件可访问后每隔几秒重试，并在写入完成时告知。`library.retrySidecars` 可按需执行此操作。

### 可靠性
- 损坏或特制的 RAW 不再能让 LightCraft 先占用数 GB 内存，然后才发现文件有问题（issue #1512）：数据长度不足其声明尺寸的压缩 PEF、图块声明的样本数远超实际内容的未压缩 TIFF 类 RAW，以及图块损坏的 ARW6，都会先被拒绝。测试集中的全部 74 个文件仍可解码。

### 可靠性
- 缩略图和预览现在由一个后台写入线程写入磁盘缓存，而不是为每张图像新建一个线程（issue #1522）。渲染速度超过磁盘写入速度时，最多有 128 MB 的图像等待；超出后会跳过写入（图像保留在内存中，由之后的渲染写入），因此慢速磁盘不会导致线程和内存堆积。

### 可靠性
- 保存目录和继续下载模型时，不再通过临时文件名处遗留的链接写入（`catalog.snap.tmp`、`model.onnx.part`）：会移除该链接并在原处新建文件，因此链接指向的文件绝不会被更改（issue #1502）。

### 可靠性
- 文件被替换的照片（外部编辑后使用“重新载入已更改的文件”）不再保留识别功能根据旧像素生成的人脸：会根据新文件重新生成；如果文件更改时扫描仍在处理旧文件，也不会把旧人脸放到新文件上（issue #1524）。

### 切换标签页时，设置窗口位置不变
- 切换标签页时，设置窗口的上边缘和宽度保持不变，标签行不再在指针下跳动。过去窗口居中显示，因此高度不同的标签页都会使它移动。

### 在放大视图上叠加布局图像
- 视图 → 放大镜叠加 → 选择布局图像… 会在放大视图中的照片上绘制带透明度的 PNG，例如杂志封面的刊头和封面文字，方便你按目标布局取景。它会适合照片大小，随缩放和平移变化，按 ⌥⌘O 可显示或隐藏。同一菜单可设置其不透明度，以及让照片在布局之外变暗的遮罩。所选布局在重新启动后仍会保留。

### 更小的 JPEG 导出文件
- 在相同品质下，JPEG 导出文件缩小 12–14 %，像素完全相同（issue #1373）：每个文件现在都带有为自身图像生成的霍夫曼表，而不是标准示例表。所有查看器都能打开它们，与之前一样。

### 可靠性
- 去边数量远超滑块上限 20 的照片（保存在损坏的目录或附属文件中）不再于每次渲染时使 LightCraft 崩溃：该数量按 20 处理。

### Nikon 单反 RAW 的镜头名称
- D700、D750、D80 或 D5300 等 Nikon 单反拍摄的照片，现在会显示所用镜头，例如“24.0-70.0 mm f/2.8”。这些相机不会写入镜头名称，因此镜头字段为空，你无法按镜头筛选或搜索。LightCraft 现在读取 Nikon 保存在自家制造商注释中的镜头范围，与 Lightroom 显示未知名称镜头的方式相同。新导入的照片会显示该信息。

### 连接存储卡时导入
- 设置 → 导入 → 相机和存储卡 中新增一个选项，可在连接相机或存储卡后立即打开导入检查，与 文件 → 从设备导入 打开的相同。默认关闭。如果 LightCraft 启动时卡已插入，则不会询问；如果有对话框打开或导入正在运行，则会等到其结束。

### Local folders
- 被App删除（或移动）的照片不再留在本地文件夹中，每次查看都加载失败并记录错误（issue #1392）：在之后的会话中再次浏览该文件夹时，它们会被排除。你已评级、加旗标或编辑过的照片会保留并标记为缺失，以免丢失更改；“我的照片”中的照片不受影响。

### 全分辨率全景
- 全景和 HDR 全景合并会保留照片的分辨率，不再止于 4000 万像素（issue #1455），与 Lightroom 一样，最高 512 MP，长边最多 65,000 像素。当完整尺寸所需内存超过电脑内存时，会按能容纳的最大尺寸生成全景（五张 51 MP 照片：16 GB 内存最高 166 MP，32 GB 内存最高 355 MP），并在消息中说明。合并时还会在每张照片投影完成后释放其像素，因此任何尺寸下所需内存都比以前少（81 MP 的拼接：4.4 GB，而不是 6.2 GB）。

### Nikon D600、D610 和 D5000
- Nikon D600、D610 和 D5000 的 RAW 右边缘不再显示亮线（issue #1627）。其传感器数据在画面之外还有几列填充数据，过去会留在图像中；这些机身现在按相机 JPEG 的尺寸显影（D600 和 D610 为 6016 × 4016，D5000 为 4288 × 2848，D90 早已如此）。D600 和 D610 的白电平现在也在画面内测量，因此填充数据不会被误认为裁剪的高光。

### 可解码更多 Canon EOS R6 Mark II C-RAW 文件
- 部分 EOS R6 Mark II C-RAW 文件（在一位摄影师的图库中约占五十分之一）只能以预览打开，并提示“Canon CRX adaptive QP value 172”或“175”。现在可从传感器数据解码。在此之前导入的照片可通过 照片 → 从磁盘重新读取 切换过来。

### Nikon RAW 不再有彩色边条
- 较旧的 Nikon 机身的 RAW 不再于一侧边缘显示细的彩色或深色条（右边缘，或竖幅照片的上边缘）：此前，被遮蔽的传感器列被当作画面的一部分显影（issue #976、#914、#1236）。D7000、D5100、D800、D800E、Df、D4、D3、D3S、D700、D300、D300S、D600、D610、D810、D4S、D5600、Coolpix A、D3000、D40X、D60、D80、D2Xs、D200、D3200、D3100、D5000、D40、D50、D70、D70s 和 Nikon 1 V1 现在显示相机自身的取景区域，比以前小几个像素。
### 空图库会引导你导入
- 没有照片的图库现在会打开带边栏的照片网格（正方形网格保持不变），而不是指向空网格的详细视图。网格和详细视图提供“导入照片…”按钮，桌面应用中还有“导入 Lightroom 目录…”按钮，并提示可将照片（桌面应用中还包括文件夹）拖放到窗口中。显示的快捷键就是“导入照片…”当前使用的快捷键。
- 在每个图库中，顶栏的“导出”旁都有“导入”按钮。

### 可靠性

### 统一的按钮样式
- 对话框中的按钮和“关于”中的 Discord 链接现在由同一个按钮组件绘制：主要（以强调色填充）、次要、危险（红色填充）和幽灵样式，共三种尺寸，可带图标或不带图标，也可仅有图标（为屏幕阅读器提供名称）。每个按钮在悬停时略微变暗，按下时更暗，键盘焦点所在处会显示圆环，并且在每个主题中，文字与填充色的对比度都不低于 4.5:1。对话框按钮高 30 点，与欢迎界面的一致。

### 对话框的确认按钮会表明它是下一步
- 在对话框中，确认按钮位于右侧，“取消”在其左侧；当它会创建或导入内容时（导入 N 张照片、合并、保存、创建、下载…），会以强调色填充。“删除”和“移除”保持普通样式，因此破坏性选项绝不会成为醒目的默认选项。
### ⇧ 点按绘制直线画笔描边
- 使用画笔时，点按一次，再在别处 ⇧ 点按：画笔会在两点之间绘制一条直线，继续⇧ 点按则从上一点接着绘制，与 Lightroom 一致。在 ⇧ 点按前更改画笔大小、羽化或流量，线条会从旧值逐渐过渡到新值。整条线为一个撤销步骤。`mask.brushStroke {connect: true}` 供智能体执行同样的操作。

### 保留你浏览过的本地文件夹
- 浏览“本地”下的文件夹现在会记录为已浏览，因此常用文件夹中的照片不会在 设置 → 性能 中设定的天数后被遗忘。过去只有 `library.browse` 命令会记录，因此即使每天从边栏浏览的文件夹也会被遗忘，下次访问时又要从头读取，这在网络共享上很慢。

### 硬边缘的修复和仿制污点
- 羽化为 0 的污点不再恰好在其半径上绘制黑色像素。这也修复了不透明度为 0% 的污点改变边缘像素的问题。现在，硬边缘不会改变半径上的像素。

### 搜索可以找到人物
- 在“搜索照片”中键入人名，可找到含有该已命名人脸的照片（issue #1449）。
- 引号可将多个词连在一起：`person:"Jane Doe"` 精确查找该人物，`"jane doe"` 查找相邻的这些词，`keyword:"new york"` 查找由两个词组成的关键字。

### 相机的对焦位置
- **视图 → 显示对焦点** (⌥F) 会在详细视图、比较视图和网格的照片上绘制相机记录的自动对焦框；在比较视图和筛选视图中也会显示，并随旋转和裁剪变化；信息面板会说明对焦方式（`AF-C · Wide · Animal Eye Tracking`）。Lightroom 没有这种视图。
- **按 Z 缩放到对焦点**：切换缩放会以对焦点为中心，因此只需按一个键即可检查主体是否清晰（视图 → 缩放到对焦点 可将其关闭）。没有对焦点的照片仍按原来的方式缩放。
- 目前支持 Sony α1 (ILCE-1) 和 A7S III (ILCE-7SM3) 的 RAW；手动对焦的照片，以及只报告画面中心的Wide 模式照片不会显示。后续会支持更多相机。详情见 [focus-points.md](focus-points.md)。
- **图库中已有的照片会在后台获取对焦点**：LightCraft 只读取每个文件中保存对焦点的几 KB 数据（机械硬盘上每秒约 100 张照片），活动列表中会显示可停止的 *正在读取对焦点*一行。照片 → 读取对焦点 可手动运行。

### 更干净的 HDR 合并
- 使用 照片 → 照片合并 → HDR 生成的 HDR，明亮的窗户不再因较亮照片的裁剪区域而带有洋红色：在紧邻裁剪区域的地方，不会使用该照片的颜色。当高光被压暗或提高饱和度时，这一问题最为明显。
- 相同的照片无论以什么顺序选择，都会得到相同的 HDR；过去，不同的顺序可能改变少量像素。

### HDR 合并保留白平衡
- 对于 LightCraft 依据相机 JPEG 着色的 RAW（CR2、NEF、ARW…），合并而成的 HDR 现在打开时的“拍摄时设置”色温和色调与原照片相同，更改白平衡也不再使它偏绿。过去，Sony ARW合并照片打开时约为 7000 K / +115，而原照片显示 4000–5300 K / +8。在此之前合并的 HDR 保留原来的白平衡；请重新合并。

## 2026-10-13

### 大型图库中的编辑保持流畅
- 小的编辑（关键字、星级、旗标、滑块）不再根据每张照片重新计算网格列表：只会重新判断编辑所涉及的照片，并放到顺序中相应的位置。在含 67,000 张照片的图库中，这一步从 37 毫秒降到 1 毫秒以内。以下情况仍会完整计算：编辑超过 256 张照片，更改相册、堆叠或关键字列表，以自身顺序显示的相册，最近添加，缺失的照片，以及询问“最近 N 天”的视图。
- 未设置筛选时，来源的照片数量直接取自该列表，不再对图库进行第二遍统计。
- 侧边面板会保留编辑不可能改变的统计：星级或滑块不会改变任何文件夹、关键字、日期、人物和数量；关键字不会影响文件夹、日期和数量。两个侧边面板都打开时，在该图库中添加关键字后的一帧从约 156 毫秒降到约 54 毫秒（关闭面板时为 2 毫秒，原为 71 毫秒）。
- 左侧面板中每个智能相册旁的数量也以同样方式随编辑更新：相册只询问编辑所涉及的照片，而过去每次编辑后都会询问图库中的每张照片（在该图库中每个相册约 25 毫秒）。这样一来，添加关键字后的一帧约为 29 毫秒。新规则、更改相册或关键字列表、编辑超过 256 张照片，以及询问“最近 N 天”的相册每到新的一分钟，仍会根据每张照片统计。
- 每次编辑时仍会根据每张照片统计的有：筛选栏中的相机、镜头和关键字列表。

### 视图可以保留其中的照片，直到你刷新
- 视图 → 刷新前保留视图（默认关闭，需手动开启；随图库保存）。开启后，即使编辑使照片不再符合视图条件，也会保留在视图中：在“无关键字照片”智能相册中添加了关键字、在“留用”中取消了旗标，或星级低于筛选栏的要求。关闭时与以前一样，照片会立即离开网格，其后的照片依次前移。视图 → 刷新视图（保留开启时，排序菜单中也有）、重新随机排列、更换来源、筛选或排序，或为智能相册设置新规则，都会显示当前符合条件的照片。
- 开始符合条件的照片仍会立即出现；删除照片，或将其从所显示的相册或文件夹中移出，仍会使其离开视图。

### 窗口以你上次使用的大小打开
- LightCraft 窗口会以上次使用时的大小打开；如果当时处于缩放 (macOS) / 最大化状态，也会恢复：过去每次都以 1600 × 1000 打开。连按顶栏缩放窗口后退出，再次打开时窗口仍为缩放状态；取消缩放后，它会恢复到之前的大小。
- 不会记住全屏状态（应用以窗口方式打开），也不会记住窗口在桌面上的位置：由系统决定放置位置。
- 在 macOS 上，通过“窗口”菜单缩放窗口，或在缩放后调整大小时，系统不会通知 LightCraft，因此它根据窗口大小判断，不确定时就视为当前大小的普通窗口：下次打开时大小与离开时相同，但不是缩放状态。通过“窗口”菜单缩放、同时程序坞位于屏幕侧边时，或缩放前窗口已与屏幕同宽时，就会如此。连按顶栏缩放的窗口会恢复为缩放状态。反过来，如果手动将窗口拖到与屏幕同宽、且几乎同高，则视为缩放状态。
- 对于脚本：用 `ui.resize` 设置的大小会像其他大小一样被记住，因此需要特定大小的脚本应自行设置。

### Keyword List: a keyword shows that one inside it is applied
- In the Keyword List (right panel ▸ Keywords), a keyword whose box is empty now carries a dot in it when the selected photos have a keyword inside it, at any depth: with `Places › Italy › Rome` on a photo, `Places` and `Italy` show the dot and `Rome` the tick. A folded keyword no longer hides that something in it is applied. Resting on the box names what is inside.
- The tick and the dash are as they were, and are about the keyword itself: all of the selected photos have it, or some do. A keyword the photos have themselves shows that, not the dot. A click on the box still gives the keyword itself to the selected photos.

### HDR 合并保留镜头校正
- 使用 照片 → 照片合并 → HDR 生成的 HDR，现在会保留照片自带的镜头校正（Sony、松下和徕卡的校正，以及某些 DNG 自带的校正，例如无人机照片）：镜头校正 → 启用镜头校正 会像校直原照片一样校直它。在此之前合并的 HDR 没有该校正；请重新合并。

### 便携模式
- 在 LightCraft 程序旁放置名为 `portable.txt` 的文件，它就会将设置、日志和下载的模型保存在旁边的 `LightCraftData` 文件夹中，而不是用户设置文件夹（issue #1200），与PhotoCraft 相同。如果该文件夹无法写入，则使用平常的文件夹，并在日志中说明原因。

### 可靠性
- 导入预设 zip 时，如果解压后远大于任何正常预设（“zip 炸弹”），会被拒绝并在消息中指明该文件，而不会请求数 GB 内存，进而可能使 LightCraft 退出。

### 可靠性
- 尺寸为零的裁剪（来自智能体或附属文件）不再让详细视图去排布一张尺寸为零的照片（其宽高比为 0 / 0，会使调试版本停止）；现在显示为单个像素的颜色。

### 可靠性
- 由智能体设置或从附属文件读取的极窄（或尺寸为零）裁剪，在开启清晰度、去朦胧、纹理或高光/阴影时，不再使渲染崩溃或挂起：它们的模糊范围被限制在画面大小以内。
- 含有修复污点或蒙版的零尺寸裁剪不再使渲染崩溃：画面之外的采样会读取其边缘。

### 可靠性
- 目录文件以仍可读取的方式损坏（或被手动编辑）的图库，在显示堆叠时不再使 LightCraft崩溃，移动文件夹时也不再使其挂起：打开时，记录会放回各自的ID 之下，堆叠只保留存在的照片（至少两张），包含自身的文件夹会移到顶层，新照片也绝不会重复使用已占用的 ID。修复的内容会写入日志。

### Nikon 镜头校正
- Nikon Z 6II、Z 8 和 Z f 的 RAW 现在打开时会应用相机自带的畸变校正，就像 Lightroom 应用内置配置文件一样：边缘附近的直线保持笔直，取景与相机的 JPEG 一致。它适用于Z 卡口镜头和使用 FTZ 转接环的 F 卡口镜头，会跟随机身防抖造成的光学中心偏移，并可在“镜头校正”下关闭。文件中的暗角校正将在以后支持。

### 缩略图缓存只留在自己的文件夹中
- 缩略图缓存不再进入指向其他位置的符号链接或联接点形式的分片文件夹（`thumbs/ab/`）（issue #1504）：精简或清除缓存不会删除其外部的文件，也绝不会通过此类链接读取或写入缩略图。

### “同步文件夹”减少对网络共享的请求
- “同步文件夹”扫描不再就文件夹中图库的每张照片询问磁盘（文件是否存在、是否有附属文件）：它刚刚列出过文件夹，直接从列表中得到答案。在网络共享上，每个这样的询问都是一次往返。通过 SMB 在硬盘上测量含 1,600 至 2,400 张照片且没有变化的文件夹：列出后的询问过去需 4.6 至 7.1 秒（每张照片约 3 毫秒），现在不到 0.05 秒。列出过程本身需要 4 至 5 秒，与以前相同。
- 当列表无法确定文件系统会如何回答时，仍会询问磁盘：以不同大小写存在的名称、链接、Windows 会以其他方式解读的名称（`aux.jpg`、含 `~` 或 `:`、以点或空格结尾）、扫描未遍历完的文件夹；如果文件夹中有名称包含 ASCII 以外的字符（变音字母、弯撇号、破折号），则询问列表中没有的每个名称。列表中有的名称仍直接得到答案。对于这类文件夹，扫描节省的时间较少，而且检查现在是在列出之后才开始，过去则是与列出同时进行。
- 文件夹列出的照片在扫描时即视为存在，即使其文件无法按路径打开（文件夹可列出但不可搜索，或路径超过系统允许的长度）：过去这类照片会被列为缺失。另外，如果扫描列出文件夹后共享断开，该文件夹中的照片也不会再变成缺失的照片。

### 大型图库：“同步文件夹”、导入和附属文件更快开始
- 打开“同步文件夹”、导入检查或进行导入时，不再先为图库中的每张照片建立表格，然后才查看第一个文件。在含 350 万张照片的图库中，过去窗口会卡住：同步扫描开始前约 6 秒（现在不到 1 秒），导入检查前 2.6 秒（现在 0.05 秒），导入前 1.7 秒（现在 0.05 秒）。扫描在自己的线程上，只查询它找到的文件和读取的内容。
- 写入单张照片的 XMP 附属文件时（将元数据保存到文件，或编辑后自动写入），不再逐一计算图库中每个共用附属文件名归谁所有：在该图库中每次写入从 2.4 秒降到不到 1 秒。
- 其他都没有变化：新文件、已存在、已移动或缺失的判断结果相同，附属文件的名称也相同。

### 人物视图中的人脸加载更快
- 未编辑 RAW 中的人脸会从文件内的相机预览截取，而不再处理 RAW（issue#1440）：Sony α1 的人脸读取 8 MB，而不是 70 MB；A7S III 的人脸约 1 MB，而不是 24 MB；在外置硬盘上快好几倍。预览太小的人脸，以及任何已编辑的照片，仍由 RAW 处理生成，以保持其外观。
- 预览采用 Adobe RGB 的 RAW（如 Sony α1）在生成网格缩略图时不再读取整个文件：与其他 RAW 一样，只读取文件头和预览。
- 人脸以几种固定尺寸保存在缩略图缓存中，因此移动缩略图滑块时不再全部重新渲染。

### 可靠性
- 黑电平保存为“非数字”（或无穷大）的 RAW 文件，或含有此类样本的浮点 DNG，在 1:1 或导出时不再使 LightCraft 崩溃：无效值读取为黑色。

### 可靠性
- 导出长度超过宽度 65,535 倍的照片（一像素宽的长条），或在“导出”对话框中打开其水印预览，不再使 LightCraft 崩溃；导出尺寸以编码器上限 65,535 像素为限。

### 可靠性
- 拖动与相邻点非常接近的色调曲线点时（并排点按两次，或曲线来自附属文件、预设或智能体），不再使 LightCraft 崩溃；该点会保持在相邻点之间。发送给`develop.curve` 的曲线点会保持顺序，附属文件曲线中含“NaN”或“inf”的点会被忽略。

### 可靠性
- 保存尺寸已损坏（宽度为 4294967295）的演示照片，现在按自身尺寸渲染，而不是按会溢出的尺寸。

### DNG 相机标识
- 当型号已包含相机品牌时，DNG 导出和转换为 DNG 不再重复品牌：`Canon EOS R6` 保持为 `Canon EOS R6`，而不是 `Canon Canon EOS R6`（#840 中的相机标识子问题）。独立的“品牌”和“型号”标签保留原始值。这不会改变颜色矩阵、相机校准或 RAW 噪点渲染。
### 从源代码构建
- 英文和简体中文构建指南现在说明了如何在内存有限的电脑上，通过命令局部的作业数和发布配置覆盖进行构建（issue #1196），以及打包配方为何可以覆盖继承的设置。默认发布配置和应用行为保持不变；该指南不保证构建适用于每台 16 GB 的电脑。
### Lightroom 目录导入
- 如果 Lightroom Classic 目录的更改仍全部在 `.lrcat-wal` 文件中（Lightroom 正打开新目录且尚未写回），现在可以导入，不再因“unsupported SQLite schema format”而失败。

### 可靠性
- 将导出放大到远超照片尺寸时（关闭“不放大”后把 2000 误输为 20000），不再使 LightCraft退出：与 Lightroom 一样，放大上限为 512 百万像素；如果所需内存超过电脑内存，则会在开始前拒绝，并说明所需的内存大小。
### 一起确认匹配的人脸
- 在人物页面上，建议人脸上的 ↑ 控件会确认该人脸，以及所有已显示且相似度相同或更高的建议，并作为一个撤销步骤。将指针悬停或焦点置于该人脸并按 A，可执行相同操作；隐藏的建议仍保持隐藏。

### 降噪效果在各种尺寸下一致
- 明亮度和颜色降噪在网格缩略图和胶片窗格中，不再显得比放大视图中强烈得多（issue #960）。其半径现在以原始照片的像素为单位，因此缩略图、适合窗口的放大视图和较小的导出看起来都像完整尺寸结果缩小后的样子；1:1 视图和完整尺寸导出不变。与 Lightroom 一样，请在 1:1 下判断降噪效果：在小尺寸下，它去除的噪点大多已被平均掉。缓存的缩略图会重新绘制。
- 如果在 LightCraft 导出或渲染时图形驱动程序重置了 GPU（issue #1337，见于使用 NVIDIA 的Windows），LightCraft 仍会停止，因为窗口无法在丢失的设备上继续绘制，但现在会提示“LightCraft 意外停止”及其原因，而不是“无法打开窗口”；下次启动时会用 CPU渲染，并说明如何重新启用 GPU。

### 重置滑块
- 将指针停在滑块名称或滑块手柄上时，现在会提示连按可重置（“曝光 — 连按可重置”），支持所有语言（issue #1436）。
- 连按滑块手柄在历史记录和撤销中只算一步。第一次点按不再把值微调到指针所在位置；点按一次手柄也不会改变值。

### 大型 RAW 上的滑块拖动
- 拖动滑块时，不再于每一帧重新渲染所编辑照片的胶片窗格缩略图；松手后才会更新。对于 64 MP 的 RAW，其中第一次渲染会再次解码整个文件，使放大视图的预览最多延迟一秒。
- 在详细视图中打开的照片，其缩略图由已解码的预览生成，而不再重新解码文件。
### 放大时的去朦胧
- 开启去朦胧后，在 1:1 下平移照片或在放大时移动滑块，不再重新采样整个原始图像来确定雾霾颜色。对于 64 MP 的 RAW（Sony A7R VI），过去每次平移和每个滑块步进需占用约 0.2 秒 CPU；现在每个滑块步进在 GPU 上约需 5 毫秒。
### RAW 文件的缩略图更快出现
- 未编辑 RAW 的网格缩略图和放大视图中的首个画面，现在来自相机保存的 JPEG 中尺寸足够的最小一个，而不总是最大的那个。对于 Sony A7R VI 文件，512 px 缩略图只需解码0.3 MB 的 JPEG，而不是 5.6 MB，速度快好几倍；带有中等尺寸 JPEG 的 Nikon 和松下 RAW也更快了。
## 2026-10-12

### Canon CR2 高光
- Canon EOS 50D、60D、450D (Rebel XSi)、500D (Rebel T1i)、550D (Rebel T2i)、1200D (Rebel T5) 和 100D (Rebel SL1) 的 CR2 文件中，过曝的高光现在视为裁剪（issue #1272）。过去它们止于白色的 81–98%，因此高光恢复会遗漏它们；压暗后，它们会带有偏色，而不是变为中性灰。
## 2026-10-12

### Pentax RAW 不再有黑边
- Pentax KP、KF、K-3 Mark III（及 Monochrome）、K-70、K-1、K-1 Mark II、K-S1、K-S2 和 645Z 的 RAW，不再于一条或多条边缘显示黑色（645Z 上为白色）条带（issue #1271）。传感器的遮蔽边框会被排除，因此这些照片会略小一些，更接近相机自身的 JPEG。之前编辑过的照片，其裁剪和蒙版可能偏移几个像素。
## 2026-10-12

### 相机外观的深阴影

- 根据 RAW 的相机 JPEG 拟合的初始外观，现在也会使用其最暗的色调（issue #1307）。含有深阴影的照片，不再需要将首个测得的色调沿直线延伸到黑色。原始文件在线时会刷新现有的智能预览，缓存的渲染也会重新绘制。
### 滑块拖动更紧密地跟随指针
- 使用 GPU 时，如果预览能在几毫秒内渲染完成，滑块拖动的预览会与滑块在同一帧绘制，而不是晚一帧（最多等待一帧时间的 40 %；较慢的渲染，例如在 CPU 上的渲染，则不会等待）。
## 2026-10-12

### 更多 Sony 相机支持开尔文白平衡
- Sony ILCA-99M2、ILCA-77M2、SLT-A33、DSC-RX10、ILCE-3500 和 ILCE-7S 的 RAW 现在也以开尔文显示白平衡，数值读取自相机保存在每个 ARW 中的白平衡预设：在相机上以 3400 K 拍摄的照片显示为3396 K，使用“阴影”预设的显示为 7493 K。与 #730 一样，只有数值改变：在旧的相对刻度上所做的编辑保持其外观，文件打开后，“拍摄时设置”会显示真实色温。
## 2026-10-12

### 其他文字的粗体文本
- 标题、选中的标签页和其他粗体位置中的阿拉伯语名称及文本，现在与旁边的拉丁文字一样以粗体绘制；过去它们始终为常规字重。
## 2026-10-12

### 较旧的 RAW 相机
- Canon PowerShot G9 的 RAW 打开时使用相机的白平衡（白平衡 → 拍摄时设置）；过去以中性默认值为起点。
## 2026-10-12

### 较旧的 RAW 相机
- Olympus E-10 的 RAW 打开时使用相机的白平衡（白平衡 → 拍摄时设置），阴影中也不再有灰雾：现在会减去文件中记录的黑电平。
### 没有 GPU 时会告知
- 如果已开启 GPU 渲染却找不到图形处理器，LightCraft 现在会在启动时提示一次，而不是悄悄地全部用 CPU 渲染，速度慢得多。帮助 → 系统信息 会说明原因。在 NixOS 上，如果在 `nix develop` 之外运行 `cargo` 构建（没有 Vulkan 加载器），就会出现这种情况；请从其中启动。
## 2026-10-12

### Leaf 和哈苏 RAW
- Hasselblad Lunar（内部为 Sony NEX-7）的 RAW 现在根据传感器数据处理，可使用所有编辑工具，而不是以内嵌预览打开。之前导入的照片可通过 照片 → 从磁盘重新读取 切换过来。
- 未压缩的 Leaf Aptus 22 MOS 不再打开为暗淡无色的传感器马赛克图像：它会作为 RAW导入，并显示内嵌预览（仅预览，并附原因），与压缩的 MOS 文件相同。
## 2026-10-12

### 放大查看的 64 MP RAW 保持已解码状态
- 在 Sony A7R VI (64 MP) 等高分辨率相机的照片上，以 1:1 平移或在放大时移动滑块，不再每次都重新解码整个 RAW。其解码后的原始图像（约 800 MB）大于默认的缓存份额（768 MB），因此刚存入就被清除。详细视图中所显示照片的原始图像现在会像预览一样保留，直到显示其他照片或视图。
- 并排显示修改前/修改后时放大，原始图像只解码一次：过去“修改前”一侧会在“修改后”旁边解码自己的副本，而在首次解码尚未完成时再次请求窗口（平移、布局调整），又会启动一次解码。
- 放大视图在屏幕上时会保留原始图像的 GPU 副本：两次平移之间停顿几秒不再将其释放，过去下次平移因此需要约一秒重新上传（64 MP RAW 为 800 MB）。缩小或切换到其他照片后才会释放。
- 保留的原始图像不再把其他内容挤出缓存：过去，一张 64 MP 的 RAW 就会占满缓存份额，因此在 1:1 下每次编辑、每次缩小以及每次切换到下一张照片时，该照片的预览和缩略图来源，以及相邻照片的来源，都要从 RAW 重新解码。

## 2026-10-11

### 关键字面板
- 点按关键字面板中的标题 **关键字** 和 **关键字列表** 可折叠或展开相应板块，因此无论所选照片有多少关键字，点按一次就能看到所有关键字的列表。折叠状态会被记住。
- 设置 → 界面 → 所选照片的关键字 → **按上级关键字分组** 会按所属的上级关键字排列所选照片的关键字：“地点 › 意大利”单独占一行，只显示一次，罗马、威尼斯等并排列在其下。较长的列表在八行后以“+N 个”截止，建议中也只显示关键字自身的名称。“完整名称”（每个关键字一个标签）仍为默认设置。
- 所选照片没有关键字时，原本显示标签的位置现在会显示“还没有关键字”。
- 在 **添加关键字** 中键入时，框的正下方会列出图库中匹配的关键字。按 ↓ 再按 Return（或点按）即可添加所列的关键字，光标仍留在框中以便输入下一个；只按 Return 仍会添加你键入的内容。图库中没有的名称会在你按 Return 之前标为新关键字，因此拼写错误不再不知不觉地成为关键字。键入时，下方的建议会保持不动。
- 选择多张照片时，关键字面板会说明所显示的关键字属于多少张照片。关键字上的 ×点按区域更大，并会单独高亮；从多张照片同时移除关键字时，现在会说明从多少张照片移除了哪个关键字，并提示可用 编辑 → 撤销 恢复。

### CR2 的 HDR 和全景合并保留颜色
- 对 Canon CR2（以及 LightCraft 依据相机自身 JPEG 拟合颜色的其他 RAW，例如 NEF 和ARW）进行照片合并时，合并后的 DNG 会具有各照片单独打开时的颜色（issue #965）。过去，CR2 的 HDR 合并结果偏绿且偏暗。
### 照片上的“正在渲染…”
- 当放大视图所显示的还不是最终照片时，照片底部会显示“正在渲染…”：RAW 解码期间显示的是相机内嵌 JPEG，编辑渲染期间是上一次的渲染，1:1 细节生成期间则是放大的画面。持续半秒后才会显示，因此快速渲染时不会出现。
- 如果 LightCraft 无法打开照片（原始文件所在的磁盘未连接，或文件已损坏），但可以显示其内嵌 JPEG 或缩略图，放大视图现在会在照片底部说明（“原图离线 · 无智能预览”或“无法打开此照片”，悬停可查看原因），而不是把该预览当作照片本身来显示。
### `--import <folder>` 支持 HEIC
- `lightcraft-cli run --import <folder>`（以及接受文件夹的 MCP 工具）现在会读取 HEIC、HEIF 和 Nikon NRW文件，与 `library.import` 支持的文件相同（issue #1080）。过去它们会被悄悄跳过。
- 比较视图和参考视图的窗格也会以同样方式显示“正在渲染…”（或照片无法打开），因此在 1:1 检查对焦时，不会把放大的预览误认为照片。

### 镜头校正
- Sony A7R VI (ILCE-7RM6) 的 RAW 会根据相机记录在每个文件中的表格校正镜头畸变，位于镜头校正 → 启用镜头校正，新导入的照片默认开启。在 33 张开启了相机校正的照片上（24–70 mm、100 mm 微距、200–600 mm），渲染结果与相机 JPEG 的偏差在 1440 px 时边角不超过 0.68 px，而过去最多相差 17 px。相机的横向色差表也会读取，但默认不应用：我们的去马赛克已消除大部分此类彩色边缘，再叠加该表反而略差。暗角表会读取但不应用：相机自身的 JPEG 也不应用它。这同样适用于无损、压缩和压缩 HQ (ARW 6.0) 的 ARW。A7R IVA (ILCE-7RM4A) 有自己的畸变校正，已对照 Sony 的导出结果检查；其他 Sony 机身也记录同样的表格，但在以同样方式检查之前不会校正。之前导入的照片可通过 照片 → 从磁盘重新读取 获得校正（前提是仍为导入时的设置）。请参阅 `docs/sony-ilce7rm6-lens-corrections.md`。

### 缩略图缓存不再被当作你的照片
- LightCraft 缓存的缩略图不再作为你的图片出现在 Windows 照片/图库或其他照片应用中（issue #610、#1066）。它们原本是图库 `thumbs` 文件夹中的普通 `.jpg` 文件，而该文件夹通常位于“图片”中，因此每个缩略图（每张照片、每种尺寸和每个编辑状态各一个）都会列为照片。现在它们以不属于图片的名称保存。已有的缩略图会直接沿用，不会重新渲染：此次更新后首次打开图库时，活动列表会在重命名期间显示“正在整理缩略图缓存”（可以停止，下次打开时继续）。
- 打开图库不再改写所显示的每个缩略图的日期，过去这会使它们每次启动时看起来都是新的。读取缩略图不会写入任何内容（只有一周未使用的缩略图会更新日期）；已读取的内容会在会话期间记住，因此缓存已满时仍会先清除未使用的内容。
- 只包含缓存的 `thumbs` 文件夹会标明自己是缓存（`CACHEDIR.TAG`），以便据此判断的备份程序将其排除。与以前一样，LightCraft 关闭时可以安全删除它。如果 `thumbs` 文件夹中还有你自己的文件（在已有该文件夹的照片文件夹中打开了图库），则不会加标记，其中的文件也保持原样。请注意，其中名称与缓存文件完全相同的文件（`ab/ab…`，含 32 位十六进制数字和`.jpg`）一直被视为缓存文件，并会随之重命名。
- 如果你退回旧版本，它会重新以 `.jpg` 渲染缩略图。之后，本版本会在使用时逐个接管这些缩略图；其余的会保留，直到缓存需要腾出空间。

### Nikon RAW 不再有彩色边条
- 较旧的 Nikon 机身的 RAW 不再于一侧边缘显示细的彩色或深色条（右边缘，或竖幅照片的上边缘）：此前，被遮蔽的传感器列被当作画面的一部分显影（issue #976、#914）。D7000、D5100、D800、D800E、Df、D4、D3、D3S、D700、D300、D300S、D600、D610、D810、D4S、D5600、Coolpix A、D3000、D40X、D60、D80 和 D2Xs 现在显示相机自身的取景区域，比以前小几个像素。

### JPEG XL 导出
- 导出为 JPEG XL（issue #247）：“导出”对话框中的 格式 → JPEG XL，智能体和 CLI 使用 `format: "jxl"`（`render in.raw -o out.jxl`）。品质设置与 JPEG 相同，也可选择无损；“压缩力度”（快速/标准）以更长时间换取更小的文件；渐进式文件会先显示粗略版本。支持 8 或 16 位，sRGB、Display P3 或 Rec. 2020（无损文件还支持 Adobe RGB 和 ProPhoto），元数据与 JPEG 相同。开启 HDR 输出时，以 HDR 编辑的照片会写为16 位 Rec. 2020 PQ。网页版暂不支持。
- 采用 Display P3 或 Rec. 2020 的有损 JPEG XL 文件现在以真实颜色打开；过去，高饱和度的颜色会明显偏淡。

### 导出到原始文件旁边
- “导出”对话框新增“导出到”：指定文件夹（与以前相同）或与原始照片相同的文件夹，与 Lightroom Classic 类似（issue #956）。选择后者时，每张照片会导出到其原始文件所在的文件夹；如果指定了子文件夹（例如 `Exports`），则导出到其中，因此来自多个文件夹的一批照片会分别位于各组原始文件旁边。“如果文件已存在”照常按文件夹生效，原始文件绝不会被覆盖。
- 如果照片在磁盘上没有文件夹（演示照片，或网页版浏览器保存中的照片），或其文件夹缺失（已移动、磁盘已拔出），则不会导出，而会单独报错并指明该照片。
- 该选择会保存在导出预设和“使用上次设置导出”中。智能体可向 `app.export` 传入`destinationMode: "sameAsOriginal"`（或 `"specificFolder"`）；此时不需要 `dir`。

### Alt/Option-drag previews
- Hold Alt (Option on macOS) while dragging Exposure, Highlights or Whites to see which areas clip to white: the photo turns black, fully clipped areas show white and areas clipped in one or two channels show those channels' colour. Shadows and Blacks do the same for clipping to black, on white (issue #937).
- In Detail ▸ Sharpening the same key shows Amount in greyscale, Radius and Detail as the fine detail being sharpened, and Masking as the mask: white is sharpened, black is protected. Radius and Detail don't change the render yet, so their preview stays the same while you drag them. Noise Reduction's Luminance, Detail and Contrast show the photo in greyscale.
- The preview lasts while the key and the slider are held, and never changes the edit, its history or exports.
- Linux: KDE Plasma (and some other desktops) move windows with Alt+drag. If Alt+drag moves the window instead, set the window manager's move modifier to Meta.

### “打开图库”能识别 Lightroom 目录
- Choosing a Lightroom Classic catalog folder in File → Open Library… (or one of its `Previews.lrdata` / `.lrcat-data` folders, or the `.lrcat`) no longer makes an empty LightCraft library inside it (issue #891). The library open now stays, and LightCraft says "This is a Lightroom catalog, not a LightCraft library" and offers **Import Lightroom Catalog…** with that catalog, or Cancel. `lightcraft-cli --library` refuses those folders too.

### Canon EOS R5 Mark II
- 此前只能以“仅预览”方式打开的 Canon EOS R5 Mark II C-RAW 文件（其中超过半数，视场景）现在可以使用所有编辑工具从其传感器数据进行显影，如同相机的其他 RAW 文件。照片之前导入的照片可通过 照片 → 从磁盘重新加载 切换。

### 切换图库
- 文件 → 新建图库… 会先询问名称，再询问存放位置，然后打开新图库（issue #902）。
- 文件 → 打开最近的图库 会列出最近 8 个图库；已不存在的（已移动、磁盘已断开）显示为灰色。“清除最近的图库”会清空列表。
- 所打开图库的名称会显示在左侧面板顶部的“我的照片”下方，以及窗口标题中。
- 为 `lightcraft-cli --library` 指定图库自身的文件（`catalog.snap`）时，会打开其所在文件夹，而不是报错“File exists”。
- 智能体可使用 `app.newLibrary {path, name}`、`app.recentLibraries` 和 `app.clearRecentLibraries`。

### Edit in PhotoCraft
- 右键点按照片 → 在App中编辑 → 在 PhotoCraft 中编辑（或 照片 → 在App中编辑，⇧⌘E），会渲染带有你的编辑的副本，与原始照片堆叠，并在 PhotoCraft 中打开。LightCraft 会在安装程序放置的位置查找 PhotoCraft（Windows、macOS、Linux 软件包、AppImage、Flatpak）；如果未安装，会在创建副本之前告知。
- 副本默认为 16 位 PSD，PhotoCraft 用 文件 → 保存 可直接存回该文件；回到LightCraft 时，副本会显示你保存的内容。
- 设置 → 常规 → 外部编辑：用于 PhotoCraft 和其他编辑器的格式（PSD 或 TIFF）、色彩空间和位深度（在其他编辑器中编辑，现为 ⌥⌘E）；如果使用便携版 PhotoCraft，还可设置其位置。
- 导出也可写入 PSD（拼合图层，8 或 16 位）。

### 更快的 GPU 导出
- 带有降噪、纹理、清晰度、去朦胧或高光和阴影调整的导出，在 GPU 上可以快得多，具体取决于显卡。在配备 AMD Radeon 780M 的 Windows 笔记本电脑上，带有这些编辑的 24 MP RAW完整尺寸导出从约 3.7 秒降到 1.9 秒。照片外观与以前相同。

### 可靠性
- 从早于 0.6 的 Windows 安装程序版本（例如 0.5.0）升级时，LightCraft 会留在原来安装的文件夹中，而不会移回 Program Files（issue #399）。如果该文件夹后来已被删除，升级时会安装到 Program Files。
- 照片在渲染时遇到 LightCraft 的错误（RAW 解码器或编辑流程中），现在会像无法打开的照片一样失败并说明原因，而不会一直渲染；其缩略图也不再等待。过去，每个此类错误都会带走一个渲染线程，因此发生几次后，所有照片都无法渲染，直到重新启动 LightCraft。错误仍会写入日志（帮助 → 打开日志文件夹），以便报告。

### 图库排序
- 排序键相同的照片（星级相同、同一批导入、同一秒内的连拍），现在依次按文件名和ID 排序，而不是按导入顺序。“最近添加”中同一批照片按文件名排列，自动堆叠也按文件名排列连拍，因此第一个文件为封面。

### More of the rendering on the GPU
- LUT profiles, masks with Refine Edges and soft proofing into a colour space render on the GPU (they used to send the whole render to the CPU; soft proofing to a printer or paper profile still renders on the CPU), and so do spot removal, defringe and the histogram (they used to bounce the image through the CPU mid-render). Results match the CPU within 3 levels in 8 bits (mean under half a level; `docs/gpu-pipeline.md`).
- Grid, filmstrip, preset and profile thumbnails render on the GPU once it is ready (about a quarter faster on an RTX 5070, and the CPU stays free for decoding raws).
- While a slider is dragged, the loupe is drawn straight from the GPU: rendering and drawing share the window's graphics device, so drafts are never copied to memory and back (`LIGHTCRAFT_GPU_WINDOW=0` turns this off).

### 大型预设集合
- 含有数千个预设的图库（整体导入的 Lightroom 集合：11 000 个预设，42 MB 的presets.json）能保持响应。过去，每个命令都要将整个列表重新序列化，以判断是否有变化（滑块每动一下约 0.6 秒）；现在只有列表更改后才会保存，滑块每动一下约需 2 毫秒。
- 预设面板只构建可见的行（及其缩略图），而不是每一帧构建所有预设；导入和 设置 → 导入 中的预设选择器也以同样方式滚动。
- 导入大型集合并打开其图库时，不再将每个预设与其他所有预设逐一比较。

### 导出幻灯片放映：PDF、JPEG 和视频
- 视图 → 导出幻灯片放映…（或 设置 → 幻灯片放映 末尾的“导出”按钮）会将幻灯片放映写出为文件，类似于Lightroom Classic 的导出 PDF、导出 JPEG 和导出视频：将视图中的照片作为幻灯片，按视图顺序包含布局、叠加以及片头和片尾画面。
- **PDF：** 每张幻灯片一页，长边为 1024、1920 或 3840 像素，JPEG 品质由你选择。每页都带有幻灯片时长和淡化效果，因此 PDF 查看器的演示模式会将其作为幻灯片放映播放，而“自动全屏显示”会要求查看器以全屏方式打开。
- **JPEG：** 在新文件夹中生成编号文件（`Holiday-001.jpg`、`Holiday-002.jpg`…）。
- **视频：** MP4（或 WebM）文件中的 AV1 视频，720p 或 1080p，每秒 24 或 30 帧：每张幻灯片按其时长显示，淡化逐帧渲染（交叉淡化，或经淡化颜色过渡）。视频目前没有声音。它采用 AV1，而不是 Lightroom 的 H.264，因为后者没有我们可以附带的开放编码器；当前的浏览器、VLC 以及较新的手机和电视都能播放。
- 导出在后台运行，并在活动列表中显示一行；× 可停止导出，且不会留下未写完的文件。无法读取的照片会被跳过，并在结束时的消息中列出。智能体可使用 `slideshow.export`（用 `slideshow.exportStatus` 获取结果）。

### 幻灯片放映模板
- 设置 → 幻灯片放映 现在以模板浏览器开头，类似于 Lightroom Classic 的模板浏览器。模板包含幻灯片放映外观和播放方式的全部设置：播放时间和淡化、布局、选项和背景、叠加，以及片头和片尾画面。点按模板即可应用；将指针停在模板上，可在旁边的预览中查看它用于所选照片的效果，而不做任何更改。
- 五个我们自制的内置模板：纯黑（黑底照片）、画廊墙（浅色墙面、白色卡纸和柔和阴影，照片下方显示说明和星级）、满屏（照片裁剪为填满屏幕）、宽银幕（16:9 加黑边，标题在角落，经黑色淡化并带片尾画面）和拍摄数据（深色背景上，每张照片下方显示曝光、ISO、焦距、相机和镜头）。
- 将当前设置保存为你自己的模板；右键点按可用当前设置更新、重命名、导出或删除，也可导入他人分享的模板。你的模板是设置文件夹中`slideshow-templates` 文件夹内的 `.json` 文件，由你的所有图库共用。
- 应用模板无法用 编辑 → 撤销 撤销（幻灯片放映设置属于图库偏好设置），因此被替换的设置会列为“之前的设置”，直到你退出：点按它即可恢复。
- 无法使用的模板文件（已损坏、来自更新版本的 LightCraft、过大）会列为已跳过，而不会影响其他模板；如果模板的身份标识图像或背景照片不存在，模板仍会应用，并附说明指出缺少什么。智能体可使用 `slideshow.templates.*`，`slideshow.preview {template}` 可渲染模板而不应用它。

### 幻灯片放映的片头和片尾画面
- 幻灯片放映现在可以以片头画面开始，以片尾画面结束，类似于 Lightroom Classic 的“标题”面板。两者可分别开启，各有背景颜色，并在中央显示你的身份标识（即在“叠加”中设置的身份标识：文字或图像）或单独的一行文字，使用身份标识的颜色或你选择的颜色，并可设置缩放。每个画面按自己的时长显示（默认为幻灯片时长），并像幻灯片一样淡入淡出。
- 片头在第一张照片之前播放一次；关闭“重复”时，片尾在最后一张照片之后播放（重复时放映会一直进行到你停止，因此不会出现片尾）。随机顺序不会移动它们，←/→ 可逐步经过它们，显示它们时控制栏会显示“片头”或“片尾”（照片计数只计算照片）。
- 在 设置 → 幻灯片放映 → 标题 中设置；那里的预览可在照片幻灯片、片头和片尾之间切换。设置随图库保存。智能体可使用 `slideshow.titles`，`slideshow.preview {title: "intro"}`可将画面渲染为 PNG。

### 幻灯片放映叠加
- 幻灯片现在可以带有 Lightroom Classic 的幻灯片放映叠加：身份标识（一行带颜色的文字，或一个图像文件，例如带透明度的 PNG 徽标，可设置大小和不透明度，也可绘制在照片后面）、以星标显示的照片星级，以及任意数量（最多 16 个）由标记组成的文本叠加：`{caption}`、`{title}`、`{file}`、`{date}`、`{exposure}`（“1/250 秒，f/8”）、`{iso}`、`{focal}`、`{camera}`、`{lens}`、`{rating}` 和其他文件命名标记，可设置大小、颜色、不透明度和可选的柔和阴影（不透明度、位移、半径、角度）。每个叠加位于幻灯片或照片的九个锚点之一，可设置位移，且绝不会超出幻灯片。
- 导出水印也可以绘制在每张幻灯片的照片上（“使用导出水印”采用你上次导出时所用的水印）。
- 在 设置 → 幻灯片放映 → 叠加 中设置；那里的幻灯片预览和 视图 → 幻灯片放映 都会显示它们。大小以幻灯片的比例表示，因此幻灯片在任何屏幕上看起来都一样。设置随图库保存。智能体可使用`slideshow.overlays`；`slideshow.preview` 现在还会返回每个叠加的位置。

### 幻灯片放映的布局、选项和背景
- 幻灯片现在可以像 Lightroom Classic 的“布局”、“选项”和“背景”面板那样布局：边距（四边链接，或各自设置）、缩放以填充整个框（裁剪照片以填满单元格）、绘制边框（颜色、宽度）、投射阴影（不透明度、位移、半径、角度），以及背景颜色，并可添加渐变色（从第二种颜色开始的渐变，可设置角度和不透明度）和背景图像（图库中的照片，可设置不透明度）。
- 在 设置 → 幻灯片放映 中设置，更改时那里现在会将所选照片显示为幻灯片（带边距参考线，按屏幕的长宽比或 16:9 / 4:3）。大小以幻灯片的比例表示，因此幻灯片在任何屏幕上看起来都一样。设置随图库保存。
- 视图 → 幻灯片放映 会播放合成后的幻灯片，并像以前一样在 UI 线程之外提前准备，因此淡化和播放控件的工作方式不变。使用默认布局（无边距、边框、阴影或背景）时，照片的播放方式与以前相同。智能体可使用 `slideshow.layout`，`slideshow.preview` 会以 PNG 返回一张合成的幻灯片。

### 幻灯片放映播放
- 视图 → 幻灯片放映 (⌥⌘↩) 现在按 Lightroom Classic 的播放设置播放：每张幻灯片的显示时长、幻灯片之间的淡化（交叉淡化，或经黑色、白色或任意颜色过渡；0 为直接切换）、随机顺序（每轮每张照片播放一次，每轮重新排序）、重复（关闭时，幻灯片放映在最后一张照片后结束），以及提前准备预览（显示当前幻灯片时渲染后两张，因此淡化不会等待或闪烁）。
- 在 设置 → 幻灯片放映（视图 → 幻灯片放映选项…）中更改；设置随图库保存。智能体可使用`slideshow.playback`；`view.slideshow` 可为单次播放接受其中任意设置（`interval` 仍用于设置幻灯片时长）。
- 播放时移动指针会显示一个小控制栏：上一张、播放/暂停、下一张、幻灯片编号和结束。空格键暂停，← / → 逐张切换（直接切换），Esc 结束。幻灯片清晰显示后才开始计时。

## 2026-10-10

### 对话框适应窗口
- 比窗口高的对话框不再超出窗口（issue #781）：在 1366×768 的屏幕上，“导出”对话框的标题及“取消”/“确定”按钮位于屏幕之外，因此无法确认。现在选项可以滚动，标题和按钮始终可见。对话框中的长列表（新功能、所有元数据、键盘快捷键）会缩短以适应窗口。能放得下的对话框外观不变。

### Mac 屏幕上的预览与导出一致
- 在 macOS 上，如果未在 设置 → 显示 中选择显示器配置文件，照片会通过窗口所在屏幕的配置文件显示（issue #787）。在 P3 屏幕上，预览过去看起来比在“预览”或“照片”中打开的导出文件更饱和。将窗口移到另一个屏幕时会随之切换；选择了配置文件后，**使用屏幕配置文件** 可恢复为屏幕自身的配置文件。

### 边栏分区
- 按你的喜好排列左边栏：拖动“相册”、“本地”、“按日期”、“文件夹”或“关键字”的标题即可移动（会有一条线显示放置位置），也可右键点按标题，选择“上移”/“下移”。
- 隐藏不用的板块：视图 → 边栏分区，或右键点按标题 → 隐藏此分区。右键点按“我的照片”标题可恢复某个板块，也可选择“重置边栏分区”。排列方式会被记住。
- 在较长的板块中滚动各行时，标题会停留在边栏顶部，因此你始终能看到自己位于哪个板块，并可在那里将其折叠。
- 各板块更容易区分：板块之间有细线，折叠箭头与各行的三角形位于同一列，指针下方会高亮显示。折叠的板块会显示包含的行数，为 0 的计数颜色更淡，没有内容的板块会加以说明，而不是消失。
- “最近删除”与“所有照片”、“最近添加”和“留用”一起列在“我的照片”下。
- “关键字”的标题中有一个 +，与“相册”相同：无需打开关键字列表即可创建关键字标签。
- 智能体：`view.sidebarSection`、`view.sidebarMoveSection`、`view.sidebarReset`；`ui.set` 接受 `sidebar`。

### 相机带有颜色矩阵的 RAW 使用开尔文白平衡
- LightCraft 已测量颜色矩阵的 52 款相机（Sony ILCE-7M3、ILCE-7M4、ILCE-7RM3、Nikon D850、Canon EOS 5D Mark III 等）的 RAW 现在以开尔文显示白平衡，与 DNG 及 Lightroom一致：“拍摄时设置”读取文件的白点（ILCE-7M3 样片：4268 K / +7），“色温”滑块范围为 2000–50000 K，日光、阴天、阴影、钨丝灯、荧光灯和闪光灯预设会设置真实的色温（issue #730）。矩阵只用于在相机的乘数与开尔文之间换算；颜色外观保持原样。
- 已编辑的内容不会改变：按旧的相对刻度设置的“自定义”白平衡，渲染结果与以前逐像素一致，并在下次编辑时变为外观相同的开尔文值。之前导入的照片，在文件打开后（或通过“重新读取”读取后）会显示其真实的拍摄时色温。
- 这些 RAW 的 Lightroom `crs:Temperature` 会按其本来的开尔文值读取（附属文件、Lightroom 目录、预设）；其他相机的 RAW 仍采用 issue #510 中相对于拍摄时设置的偏移。两种开尔文刻度来自不同的矩阵，在 ILCE-7M3 上相差约 7–10%；哪一种有偏差尚无定论。

### Fujifilm 镜头校正
- 59 款相机的 Fujifilm RAF 现在会应用相机保存在文件中的镜头校正：畸变（使用相机自身的缩放来填满画面）和暗角，与 Panasonic 和 Sony 文件相同。“镜头校正”配置文件控件可调整或关闭它们，DNG 导出也会保留它们。横向色差数据不会应用：我们的去马赛克已经对齐各颜色平面。详情和测量结果：`docs/fuji-lens-corrections.md`。

### Appearance
- 设置 → 界面 → 外观模式：与系统同步、深色模式或浅色模式，下方是浅色和深色主题卡片，各自预览其主题（深色：炭灰，即一直以来的外观，或午夜；浅色：银色或纸白）。新安装和现有安装都保持深色；跟随系统需自行开启。
- 顶栏的外观按钮在自动、浅色、深色之间循环（显示器、太阳或月亮图标），视图 →外观 列出各种模式和主题。在 Linux 上，“自动”会随桌面门户的配色方案变化而变化，无需轮询。

### 添加到 Apple 照片 (macOS)
- “导出”对话框新增 **添加到 Apple 照片**，可选择指定相册。文件照常导出到你的文件夹，然后添加到“照片”中该名称的顶层相册（不存在时会创建）。提示消息会说明“照片”添加了多少张，或为何一张也没有添加。“使用上次设置导出”和导出预设会重复此操作。
- 首次使用时，macOS 会询问 LightCraft 是否可以控制“照片”。“照片”可能会询问重复项；它跳过的文件会显示为部分导入。
- 智能体：`app.export {addToPhotos, photosAlbum}`，已在磁盘上的文件用 `export.addToPhotos {paths}`，以及`export.photosImports`。请参阅[添加到 Apple 照片](apple-photos.md)。

### 活动列表
- 长时间运行的任务集中显示在顶栏下方的左上角，与 Lightroom Classic 相同（issue #345）：导入和文件夹扫描、导出（及照片小样 PDF）、同步文件夹、生成预览/智能预览、Lightroom 目录导入、照片合并、模型下载、人脸扫描、AI 降噪和查找缺失的照片。每行显示任务名称、进度条、计数和正在处理的内容；× 可停止能停止的任务。最多显示三行，之后为“+N 个”。单独的导出面板以及进度窗口和提示消息已取消。
- 有可停止的任务正在运行时退出，会先询问（“仍然退出”会将其停止）。
- 智能体可用 `activity.list` 和 `activity.cancel` 列出和停止任务；`ui.inspect` 将其报告为 `activity`。

### 重新导入已删除的照片
- 如果导入的文件对应的照片在“最近删除”中，会恢复该照片及其编辑、星级和相册（issue #706；过去导入会以“已在图库中”为由跳过它，而网格却显示它已删除）。导入检查会核对此类文件，将其标为“将恢复”，并计入“在最近删除中”；旁边的选项（恢复/作为新照片导入/保持不变）现在默认为“恢复”。拖放到窗口中的文件也会恢复照片，并提示“已从最近删除中恢复 1 张照片”。如果已删除照片的文件被移动过，会将其重新链接到所导入的文件。在“本地”中浏览文件夹、自动导入和 Lightroom 目录导入绝不会恢复任何内容。智能体：`library.import` → `onDeleted` 默认为 `restore`（`skip` 保留旧的行为，`fresh` 导入全新副本并删除旧记录）。

### 格式
- 文件扩展名不区分大小写：Nikon 写入的 `IMG_0001.JPG` 和 `DSC_0002.NEF`、重命名后的`.Jpg`、`.XMP` 附属文件均可识别。添加照片或文件夹、浏览文件夹（本地）、拖放、CLI 和附属文件查找一直如此；但 Linux 上的“添加照片”对话框直到 0.5.0 才支持（GTK 和桌面门户匹配`*.jpg` 时区分大小写，因此 `.JPG` 和 `.NEF` 文件被隐藏——issue #342 和 #705）。

### 可靠性
- 关闭图库时会显式释放其锁（issue #680）。在 Linux 和 macOS 上，锁过去随文件句柄一起释放，而另一个线程恰好在此时启动的程序会持有该句柄的副本，直到完全启动，因此立即重新打开图库可能会被拒绝，并提示“此图库已在另一个LightCraft 程序中打开”，尽管没有程序打开它。目前已知发布的应用中没有任何情况会遇到这一间隙；它使一项锁测试时好时坏，此修复彻底消除了该间隙。

## 2026-10-09

### HDR PNG 导出
- 开启 **HDR 输出** 后，以 HDR 编辑的照片现在可以导出为采用 PQ 曲线和 Rec. 2020 的 **16 位 PNG**，与 HDR AVIF 相同：亮度一致，SDR 白点为 203 cd/m²，并记录内容亮度级别。
- 颜色由 PNG 的 `cICP` 块描述，而不是 ICC 配置文件。支持 HDR 的查看器（例如当前基于 Chromium 的浏览器）会以 HDR 显示；**不读取 `cICP` 的查看器会将 PQ 值当作 sRGB 显示**，因此图片在其中显得平淡发白。这是 PQ PNG 的工作方式，并非文件损坏：如果希望图片在任何地方都显示正常，请在开启 HDR 输出时导出 JPEG（SDR 图像加增益图）。

### 智能相册规则
- 规则编辑器的字段菜单已分组：顶部为星级、留用旗标、颜色标签和任意可搜索文本，然后是来源、文件、日期、关键字和人物、描述、相机信息、位置、大小、编辑和辅助选片等子菜单。
- 新字段：关键字数量（“2 个或更多”、“正好 2 个”…）、人物和人物数量（已命名的人脸）、快门速度（写作1/250）、文件扩展名、视频时长、副本名称、在堆叠中、替代文本、城市、州/省、国家/地区、长边、短边、长宽比（横向/纵向/正方形）、已裁剪和处理方式（彩色/黑白）。大小规则按显示的照片测量：“百万像素”现在计算裁剪后的照片，与长边、短边和长宽比相同（一张 24 MP 的照片裁剪为正方形后是 16 MP）。
- 选项值在每种语言中都显示为文字：“公共领域”、“留用”、“黑白”，而不是`publicDomain` 之类的 ID（规则和智能体仍使用 ID；`album.ruleFields` 新增 `choiceLabels`）。
- 规则值会经过检查：星级为 9、日期为 2026-13 或“banana”、“介于”的两个日期颠倒、“最近 0 天内”、不存在的颜色标签、“包含”却没有要查找的内容、已不存在的相册或空的组，都会连同其规则一起报告（“规则 2.1：没有 0–5 的星级为 9”），而不是悄悄地什么都不匹配或匹配所有照片。新的日期规则从当前年份开始。
- 智能相册可以包含或排除另一个智能相册：“关键字包含 travel”且“相册不是 Excluded Photos”会排除 Excluded Photos 所匹配的一切，并随其规则变化。相册选择器像边栏一样显示你的相册（点按可打开文件夹），也可键入名称或文件夹的一部分来查找（用 ↑ / ↓ 和 Enter 选择）；无法选择的相册（例如会使相册包含自身的）显示为灰色并附原因。在对话框中打开下拉列表或日历时按 Esc，只会关闭该列表或日历。
- 日期规则带有日历按钮：以你的语言选择某天、某月或整年（年/月/日）；“介于”的两个日期无法以颠倒的顺序选择；Esc 只关闭日历。日历选择日期而不是时间（时间需键入，选择日期会将其替换）。仍可键入，且“2026-10-01 10:00”（用空格代替T）现在可以匹配。
- 规则问题会以你的语言显示，并以菜单中的名称指明字段（“标题：需要指定要查找的内容”）。
- 规则不再有效的智能相册（所检查的相册已删除）在边栏中标有 ⚠；其工具提示说明需要修正什么，`albums.list` 会报告 `problems`。
- 编辑智能相册的名称和规则是一个步骤：要么都生效，要么都不生效，撤销一次即可全部恢复（`album.setRules` 接受 `name`）。
- 规则编辑器会在每条需要修正的规则下方标出问题，并在修正之前禁用“确定”。相册规则为“是”或“不是”某个相册，用相册选择器选取。
- 是/否字段（有编辑、已裁剪、有 GPS…）显示为“是”/“否”，而不是 true / false。以 `"false"` 发送的规则现在表示否（过去视为是），既非是也非否的值会被拒绝。
- “任意可搜索文本”还会查找州/省、替代文本、人物和虚拟副本的名称。

### 关键字列表文件
- 文件 → 导入关键字… 和 导出关键字… 可像 Lightroom Classic 一样读写关键字列表文件（每行一个关键字，每级一个制表符，同义词放在大括号中，不导出的关键字放在方括号中）。Capture One、darktable、Adobe Bridge 和 Photo Supreme（其 Formatted Vocabulary File）使用相同的文件，因此关键字列表可以在它们与LightCraft 之间互通。导入会添加你没有的关键字，作为一个撤销步骤；无法读取文件时会指出是哪一行，或提示将其保存为 UTF-8。导出时会提醒 Capture One 不会导入的关键字，并列出该格式无法表示的关键字（例如带方括号的名称），这些关键字会被略去，以确保文件始终可以重新读取。

### 关键字集
- 关键字集 → 编辑关键字集… 可直接编辑一个集的九个关键字，每个 ⌥ 键对应一个字段，还可将其重命名（或将编辑另存为新的集）。空字段会使其按键留空，而不会移动后面的关键字；编辑“最近使用的关键字”并为其命名，会保存为新的集。

### 关键字输入框
- 关键字面板顶部的标签是所有选定照片的关键字，而不只是当前照片的；只有部分照片具有的关键字标有星号（悬停可查看数量）。只有 × 会从所有选定照片中移除关键字；标签的菜单作用于所选照片（添加到全部、移除、显示照片、编辑），不再从整个图库中删除关键字。
- 切换到“及上级”可查看关键字及其上级关键字，切换到“将导出”可查看所选照片导出的文件会带有的关键字。
- 关键字集的按钮和建议也随所选照片变化；输入框有剪切/复制/粘贴菜单，在涂抹工具的输入框中按 Return 会开始涂抹。

### Keyword List
- 关键字面板末尾有关键字列表，与 Lightroom Classic 相同：列出每个关键字及其照片数量，包括还没有照片使用的关键字。你可以筛选列表，勾选关键字以赋予所选照片（短横线表示只有部分照片具有），或点按箭头查看其照片。
- 用 + 创建关键字（可置于所选关键字之内、带同义词，并可赋予所选照片），连按可编辑，用 − 删除（需确认）。右键点按可使用更多命令：在其中创建、将新关键字置于此关键字之内、清除未使用的关键字。
- 将关键字拖到另一个关键字上可将其嵌套，拖到列表标题上可移回顶层；从网格拖到关键字上的照片会获得该关键字。
- 右键点按 → 将新关键字放入此关键字中：新关键字（用 + 创建或在上方输入框中键入）会放入其中。没有选择照片时列表也会显示，便于先设置关键字。
- 关键字标签选项决定导出的文件带有哪些内容：导出时包含、导出上级关键字、导出同义词。导出时现在会将关键字名称写入 `dc:subject`，将其路径写入 `lr:hierarchicalSubject`；从文件导入（或从附属文件读取）的关键字会保留 `lr:hierarchicalSubject` 给出的层级。

### 文本字段
- 右键点按“搜索照片”、滑块的键入值、信息面板的字段、新建相册、重命名相册、新建智能相册、重命名关键字、合并关键字等对话框的名称字段，或未命名人脸下方的名称字段，即可使用剪切、复制、粘贴和全选。在其中按 Esc 会恢复开始键入之前的文本（在信息面板中不再保存它）。在这些对话框中按 Return 现在会确认，且打开时名称已选中。更多字段将陆续支持。
- On Windows and Linux, Ctrl+C outside a text field copies edit settings and Ctrl+V pastes them (⇧Ctrl+V: Paste Selected Settings). Ctrl+V only reaches LightCraft while the system clipboard holds text; otherwise use Edit ▸ Paste Edit Settings.

### Dialogs
- 系统信息、所有元数据和新功能的末尾只有一个“关闭”按钮，与“关于”相同，而不是“取消”和“确定”（issue #782）。

### Synchronize Folder
- 在边栏的“文件夹”分区中右键点按文件夹（或启动磁盘以外的磁盘）→ 同步文件夹…。会在后台扫描该文件夹及其中的文件夹，查找磁盘上新增的照片、文件已消失的照片、文件在该文件夹内被重命名或移动的照片，以及被App更改的 XMP 附属文件；然后选择要执行的操作：导入新照片并重新链接已移动的照片（默认），将缺失的照片移到“最近删除”，读取元数据更新。如果文件夹所在的磁盘未连接，会如实报告。同步在后台运行，并在活动列表中显示一行（× 可停止）；所做的一切是一个撤销步骤，不会改动磁盘上的任何文件。智能体可使用 `folder.scanChanges` 和 `folder.synchronize`。

### 文件夹颜色标签
- 在边栏的“文件夹”分区中右键点按文件夹（或启动磁盘以外的磁盘）→ 设置颜色标签 → 某种颜色或“无”。该行会在照片计数前显示颜色标签圆点。智能体可使用 `folder.label`（`path`、`label`）；`library.folders`会报告每行的 `label`。
- 在 LightCraft 中重命名或移动文件夹时，颜色标签会跟随文件夹，其中各文件夹的颜色标签也一样；撤销和重做会随之来回变动。
- 目录格式现为版本 4（`Catalog.folder_records`、`Op::SetFolderRecord`）。本版本打开过图库后，旧版本会拒绝打开它，与每次格式更改时一样。

### 显示器配置文件
- 设置 → 显示 → 选择配置文件… 可通过显示器的 ICC 配置文件（矩阵/TRC 或基于 LUT）显示照片，因此在广色域和经过校准的显示器上颜色准确，而不会过饱和。详细视图直接渲染到显示器自身的色域；缩略图和其他预览会转换到该色域。直方图、预览缓存和导出不变。智能体可使用 `app.displayProfile`。请参阅[显示配置文件](display-profiles.md)。

### 高光和阴影（处理版本 2）
- 高光和阴影会保留所调整色调中的精细细节（issue #632）：在明亮的天空上降低“高光”不再使其中的树枝、线条和纹理变得平淡，提高“阴影”会保留暗部的纹理，效果与“曝光度”相近；明暗区域之间的边缘与以前一样锐利。这是渲染处理版本 2：新照片（以及“重置”）会使用它，已编辑的照片保持原有外观，直到你选择 照片 → 更新到当前处理版本。请参阅[处理版本](process-versions.md)。

### Masking
- 在所选径向渐变的椭圆内任意位置拖动即可移动它，包括旋转过的椭圆和复合蒙版中的径向组件。边缘和旋转控制点保持原有功能，撤销一次即可还原整个拖动操作。

### 裁剪旋转
- 在裁剪框之外（拖动可旋转照片的位置），指针为弯曲的双向箭头，旋转时会在旁边显示角度（issue #534）。要设置精确角度，请在“拉直”下新增的“角度”字段中键入并按 Return（Esc 保留旧角度；也可使用逗号作小数点），或点按“拉直”的数值；悬停在任何滑块的数值上，现在都会提示可以键入。

## 2026-10-08

### 相册树
- 相册文件夹使用与“本地”、“按日期”、“文件夹”和“关键字”相同的三角形折叠。
- 右键点按文件夹 → 新建 → 创建相册… / 创建智能相册… / 从筛选条件创建智能相册… / 创建文件夹…会在该文件夹内创建（`dialog.newAlbum`、`dialog.newFolder`、`dialog.smartAlbum`、`dialog.newSmartAlbum` 接受 `parent`）。
- 将相册或文件夹拖到某个文件夹上可将其移入（折叠的文件夹在指针停留 0.6 秒后打开；拖到“相册”标题上可移回顶层；Esc 取消；将拖动的相册或照片停在边栏的上边缘或下边缘附近会使其滚动）。放到另一个相册的上半部或下半部，或另一个文件夹的边缘，可置于其前或其后：该文件夹此后即为手动排序。右键点按 →内容按 A–Z 排序（或在顶层使用 ＋ → 相册按 A–Z 排序）可恢复按名称排序。要将文件夹放在已打开的文件夹之后，请先将后者折叠（已打开文件夹的底部表示“放入其中”）。智能体可使用 `album.reorder`（`id`、`parent?`、`before?`）和 `album.sort`。
- 目录格式现为版本 3（`Album.order`、`Op::SetAlbumOrder`）。本版本打开过图库后，旧版本会拒绝打开它，与每次格式更改时一样。

### AI RAW 降噪
- “细节”中有针对单张照片的 AI 降噪开关和数量。Bayer RAW 照片使用可随时清除的缓存，预览与导出一致，并采用纯 Rust 的 CPU/GPU 推理。
- Optional models are installed separately after accepting their terms; no weights are bundled. See [setup and limitations](denoise.md).

### 图库键盘筛选
- 颜色标签会为正方形网格和详细视图胶片窗格中的缩略图周围着色，并在照片网格中沿照片底部显示半透明色带。颜色标签确认消息使用相配的浅色。
- 设置或清除颜色标签时，底部会短暂显示确认消息，与设置星级相同；自定义颜色标签名称也会出现在消息中。
- 在 macOS 上，星级 `0–5`、颜色标签 `6–9` 以及留用/取消旗标 `P/U`，即使显示在原生菜单中，现在也能传到应用（issue #283；改编自 PR #261）。
- `Shift+6–9` 设置颜色标签并前进。`Shift+P` 在照片网格和正方形网格中留用并前进；在其他视图中则打开“预设”。开启“自动前进”时，Shift 仍只移动一次。
- 帮助 → 键盘快捷键 包含数字键的绑定。请参阅[图库快捷键](library-shortcuts.md)。

### Keyboard shortcuts
- 快捷键可以编辑：帮助 → 键盘快捷键 (⌘/) 会列出所有命令并带有搜索框；点按某个快捷键，然后按新的按键（Esc 取消），× 将其移除，↺ 恢复原始设置，“全部重置”撤销所有更改。原本属于其他命令的按键会移到新命令。菜单会显示新的按键；智能体可使用 `app.setShortcut`。
- 在“选择要复制的编辑设置”(⇧⌘C) 和“粘贴所选设置”(⇧⌘V) 中，按 Return 相当于“确定”，按 Esc 则取消（issue #735）。

### 格式
- 现在可以打开 HEIC/HEIF 照片（iPhone 和 Mac）：通过可选的 `lightcraft-heif` crate（heic-rs，纯 Rust），位于编解码器的 `heif` 功能之后——支持 8 位和 10 位、Alpha、网格图块、容器的旋转/镜像/裁剪、ICC、EXIF 和 XMP。默认关闭（HEVC 专利由分发者决定，与 PhotoCraft 相同）；官方构建会传入 `--features heif`。
- HEIC 颜色现在与 libheif 的差异不超过一个码值（过去最多约差 10）：遵循 HEVC 码流自身的全范围/矩阵标记（iPhone 照片为全范围），色度的上采样与 libheif 相同，网格采用其图块的 ICC 配置文件，`imir` 按 libheif 写入的方式镜像。导入 HEIC 时从容器读取尺寸，而无需解码；小预览使用文件内嵌的缩略图。发行软件包（macOS、Windows、Linux、FreeBSD、Nix）现在确实包含 HEIC 支持；不含该支持的构建会在导入时对每个 `.heic`/`.heif` 报告“此构建不包含 HEIC/HEIF 支持”。

### Editing
- “色调”滑块的方向现已正确（issue #188、#321）：向左增加绿色，向右增加洋红，与其轨道所示及 Lightroom 一致；Lightroom XMP 附属文件中的色调值现在也与那里的渲染一致。早期版本中保存的自定义色调现在会向相反方向偏移；请重新设置（或重新运行“自动”/白平衡选择器）。
- DNG（以及其他带有颜色矩阵的 RAW）的白平衡，现在会像 Lightroom 一样，通过相机自身的颜色矩阵按新的白点重新显影照片，而不是在拍摄时设置的渲染结果上偏移颜色：由所选白点照亮的灰色会呈现为灰色，饱和的颜色会按相机记录的方式变化。吸管和“自动”使用相同的模型。这些照片上的自定义白平衡，渲染效果与以前略有不同。
- 裁剪（issue #295）：“锁定”开关会在所有控制点上保持长宽比，“自定义”可使用你自己的比例（应用），将控制点拖到图像边缘时会停在那里，而不会使裁剪框变形。

### 图库和视图
- 触控板：双指张合可围绕指针缩放，双指滚动可平移照片；平移时照片会保持在视图之内。在放大的照片上使用普通鼠标滚轮也会平移照片。
- 边栏中的“文件夹”分区会列出照片导入时所在的文件夹；选择一个即可查看其中的照片。
- “全选”和多选会在网格和胶片窗格中显示所有选定的照片，而不只是当前照片（issue #187、#298）。导入位于“最近删除”中的文件时，会询问是将其留在那里、恢复它们（连同编辑），还是作为新照片导入；在已删除照片视图中，“照片”菜单有“清空最近删除”。
- “导入照片”检查窗口打开时更大，且可调整大小；其照片网格会填满窗口（issue #337）。按住 Shift 点按可勾选或取消勾选一系列照片（issue #338）。
- 文件夹包含多种文件类型时，“导入照片”检查中每种类型各有一个开关（`ARW · 120`、`JPG · 120`）：可以只导入 RAW，而不导入旁边的 JPEG（issue #344）。

### Languages
- 界面现提供西班牙语（issue #371）、德语和俄语（编辑 → 语言），此外还有英语、中文（简体和繁体）、日语和巴西葡萄牙语。

### Editing
- 可在任何滑块中键入精确数值（issue #322）：点按名称旁的数字，键入（`1.5`、`-20`、`5600`）并按 Return；Esc 保留旧值。

### Editing
- “亮度”、“颜色”和“细节”板块标题上的眼睛图标现在会隐藏相应的调整，与“效果”、“镜头校正”、“几何”和“校准”原有的行为相同（issue #316）。

### Library
- Choosing a date under By Date or a keyword under Keywords shows those photos from All Photos, as their counts promise, instead of filtering whatever album or folder was open, which often showed nothing (issue #341). ) )

## 2026-10-07

### RAW 解码
- Olympus ORF RAW 现在也会使用根据相机自身 JPEG 拟合的初始外观，而不再显得平淡灰暗（E-1、E-400 和 XZ-2 测试集文件：全部通过），白平衡相对于拍摄时设置的外观，与其他格式相同。在一张 E-1 照片上，初始渲染与 Lightroom 的 ΔE00 从 11.3 降到 8.3。已导入的照片会在重新渲染时采用。
- 未压缩的 Samsung SRW 文件现在作为 RAW 打开：NX5、NX10、NX11、NX20、NX200、NX210、NX1000、NX1100、EX1和 WB2000。压缩的文件（NX1、NX30、NX300、NX500、NX2000、NX3000、NX3300、NX mini）仍通过相机 JPEG 打开。已导入的照片在“重新读取”后采用此更改。
- 有 52 款相机（22 款 Canon、11 款 Nikon、11 款 Sony、3 款 Fujifilm 和 5 款其他相机，以及它们的别名）的 RAW，在相机 JPEG 无法拟合时不再以中性后备外观打开：而是以颜色矩阵为起点，该矩阵根据相机实测的光谱灵敏度拟合，数据来自 Academy Software Foundation 的 rawtoaces-data。相机配置文件和对照片自身 JPEG 的拟合仍然优先，因此原有拟合外观的照片保持不变。请参阅[相机预览颜色](camera-preview-colour.md#spectral-camera-matrices-and-the-order-of-precedence)。
- Canon CR2 RAW 打开时不再过暗且阴影死黑：过去测量黑电平时用到了已受光的边框列（位于 Canon 所记录图像区域的左侧），在 EOS 6D 上偏高了范围的 4%。现在只在被遮蔽的列上测量（测试集中的 8 款机身，EOS 40D 到 5DS R）。在一张 6D 照片上，初始渲染与 Lightroom 的 ΔE00 从 7.6 降到 5.2。
- Canon CR2 和 Pentax PEF RAW 现在也会使用根据相机自身 JPEG 拟合的初始外观，与 ARW、NEF、RW2、RAF和 CR3 相同，而不再显得平淡、饱和度不足（issue #310）。已导入的照片会在重新渲染时采用。
- JPEG XL 压缩的 DNG (DNG 1.7) 现在可以打开：无损图块逐样本精确解码（已用合成文件检查）；有损图块也可解码，并保留高于 1.0 的原始值而不裁剪（已用一个真实文件检查）。如果有图块无法解码，文件会以其内嵌预览打开并附原因，而不是显示黑色图块。保存在 DNG 中的 JPEG XL 预览与内嵌 JPEG 的用法相同。
- 现在会读取 Apple ProRAW 的增益表映射（其局部色调映射，`ProfileGainTableMap`），并在导出照片或转换为 DNG 时保留。默认不应用：Lightroom Classic 渲染 ProRAW 时也不使用它。要按 iPhone 的方式查看 ProRAW，请开启 配置文件 → 相机局部色调映射（仅对带有该映射的照片显示）；此选项按照片设置，因此预设和“复制设置”会包含它。
- 自带分割遮罩（DNG 语义蒙版）的 iPhone ProRAW 和其他 DNG，在使用“选择天空”、“主体”和“背景”蒙版时会采用这些遮罩，而不是我们的启发式算法，因此选中的是相机识别出的天空（已用一个 CC0 iPhone 12 Pro ProRAW 检查）。没有遮罩的照片不变。
- Panasonic 和 Leica 的 RAW（RW2、RWL）现在会校正镜头畸变，方式与相机校正自身 JPEG 相同（issue #256）：相机记录在文件中的校正会通过 镜头校正 → 启用配置文件校正 应用，新导入的照片默认开启，取景与相机的 JPEG 相同。过去在 12 mm 端，12–32 mm 套机变焦镜头的边角偏差约为图像宽度的 5%。拍摄时关闭校正的文件不变；此更改之前导入的照片在重新导入后获得校正。
- Canon CR3 RAW 现在根据传感器数据显影：无损 RAW 和 C-RAW，已在 EOS M50、R100、R8 和 RP 上逐样本检查（RP 还包括 1.6× 裁剪模式）。解码器尚无法读取的 CR3 文件仍像以前一样以内嵌 JPEG 打开。
- Canon EOS R7 的 C-RAW 文件现在也根据传感器数据显影，而不是以内嵌 JPEG 打开。对于之前导入的 R7 C-RAW，照片 → 从磁盘重新读取 会采用原始数据。
- LightCraft 尚无法解码的 Canon CRW、Minolta MRW、Sigma X3F、Kodak KDC、Leaf MOS 和 Epson ERF 文件，现在会以“仅预览”方式导入并使用其内嵌 JPEG，而不是失败。原始数据已损坏但预览完好的 RAW 也是如此。
- 原始数据位于 TIFF 专用块中的 RAW 文件（Phase One / Leaf IIQ、Canon EOS-1D / 1Ds 和 Kodak DCS TIFF）不再作为缩略图大小的普通图像打开。它们会被识别为 LightCraft 尚无法解码的RAW，以“仅预览”方式导入，并附原因。
- Sony ILCE-7M4 缩小尺寸的无损 ARW 现在可将子采样 YCbCr 块解码为线性 RGB，保留 RAW 编辑与全分辨率导出，而不使用内嵌的 JPEG 预览。
- 相机 JPEG 经过镜头校正的 Sony A7R II（及其他）RAW，打开时不再灰暗（issue #232）：如果未对齐的边缘影响了对全部像素的拟合，初始外观会改为在远离边缘处与相机 JPEG 拟合。

### Lightroom Classic 目录
- 文件 → 导入 Lightroom 目录… 可直接打开 `.lrcat`，原始文件在原位置引用。星级、旗标、颜色标签、关键字、收藏夹/收藏夹集、虚拟副本和受支持的编辑都会迁移；默认保留现有的 LightCraft 编辑。源设置/历史记录会归档，不支持的字段会报告，原始 Lightroom 数据库保持只读。渲染效果为近似。

## 2026-10-05

### 可靠性
- Windows 安装程序会询问 LightCraft 的安装位置（默认为 Program Files；升级时保留你选择的文件夹），最后一页会说明已安装，并带有“启动 LightCraft”复选框。过去它结束时没有任何提示，因此安装成功看起来却像什么都没发生（issue #18、#399）。静默安装（`/qn`、`/passive`）不显示对话框，并接受 `INSTALLFOLDER=...`。
- 如果桌面应用无法打开窗口（例如没有可用的图形设备），现在会在消息框中说明并指出日志文件，而不是无声无息地退出（issue #260）。
- 在 Linux 和 FreeBSD 上，文件对话框（导入照片…、打开图库、导出、预设、关键字列表…）是LightCraft 窗口的子窗口。过去在 Wayland 上，xdg-desktop-portal 选择器会作为单独的顶层窗口打开（门户日志中有“Failed to associate portal window with parent window”）：平铺式合成器会将其放在应用旁边，而 LightCraft 全屏时它会完全被遮住，因此“导入照片…”看起来像是卡死，直到找到并关闭该对话框。
- 在 macOS 上，显示在菜单栏中的单键快捷键现在可以使用：E、C、H、M、⇧P、I、K、D、星级 0–5、颜色标签 6–9、P / U 等过去不起作用，因为 macOS 只将 ⌘ / ⌃ 组合键和功能键传给菜单栏，而应用以为菜单栏会处理，便忽略了这些键。菜单之外的按键（空格、G、X、⌫）和 ⌘ 快捷键不受影响。
- `--memory` 会话现在信守不保存任何内容的承诺（issue #164、#169）：在其中所做的界面更改不再写入 `ui.json`（过去会替换已保存的设置），GPU 崩溃标记也不再在那里创建设置文件夹。图库无法打开时提供的临时会话也是如此。
- 桌面应用会保留日志文件：设置文件夹中的 `logs/lightcraft.log`（Linux 为 `~/.config/lightcraft/logs/`），旁边还有前两次运行的日志，因此从桌面菜单或程序坞启动时出现的警告和崩溃，也可以附到错误报告中。`LIGHTCRAFT_LOG` 的用法与以前相同；`RUST_LOG` 接受 env_logger 样式的指令。请参阅 README → Quick start → Logs。
- 帮助 → 打开日志文件夹 会在文件管理器中显示该日志文件（访达、资源管理器，或 Linux 上的文件夹），因此无需寻找设置文件夹即可将其附到报告中（issue #260）。
- `lightcraft-cli` 也会将警告记录到 stderr（issue #168）；`LIGHTCRAFT_LOG` 或 `RUST_LOG` 可选择其他级别。
- LightCraft 不再在 Vulkan 驱动损坏的 Windows 电脑上启动时崩溃（问题 #136，例如某些 Intel UHD 630 显卡驱动）：在 Windows 上，窗口和 GPU 渲染仅使用 DirectX 12，除非明确要求，否则绝不加载 Vulkan 驱动按需使用。`LIGHTCRAFT_GPU_BACKEND=dx12 | vulkan | metal | off`（或 wgpu 的 `WGPU_BACKEND`，GPU 渲染此前会被忽略）选择图形后端；`off` 表示使用 CPU 渲染。GPU 现在会在窗口已启动，并且仅在 设置 → 性能 → 使用 GPU 渲染 开启时生效；如果 LightCraft 在启动 GPU 时，下次启动将以 GPU 渲染关闭状态开始，并说明如何重新开启。
- 当其他程序的 `dxcompiler.dll` 位于 DLL 搜索路径而缺少其 `dxil.dll` 时，Windows 应用不再在启动时因“Parent device is lost”而退出（issue #471）：DirectX 12 着色器现在始终使用Windows 内置的编译器 (FXC) 编译。`WGPU_DX12_COMPILER=dxc` 可改用 `dxcompiler.dll`。
- 导出和渲染绝不会覆盖照片原图（问题 #93）：当导出到照片所在文件夹且使用同名且使用“覆盖”（或“使用上次设置导出”重复执行）时，来自控制通道或 MCP，合并预览路径或 `lightcraft-cli render IMG.jpg -o IMG.jpg` 会被明确拒绝，并给出清晰的消息，原图则逐字节保留。早前的普通导出在用户要求时仍会被覆盖。导出文件会先写入临时文件，再重命名到位，因此磁盘已满或硬盘被拔出绝不会留下截断的文件；“原始”导出的 XMP 附属文件也遵循“如果文件已存在”选项。
- 转换为 DNG、复制为 DNG、照片合并和智能预览不再直接写入最终文件（问题#106）：DNG 会先与原始数据核对，写入临时文件、同步并读回校验，然后才获得其名称（绝不替换现有文件），然后才重新关联照片或移除 RAW 副本——写入失败时不留下 DNG，并保留原始文件。智能预览采用同样的写入方式；损坏的（因崩溃或（磁盘已满）不再被算作已构建，可用“构建智能预览”重新构建。
- 导入 → 复制 会像移动一样校验每一份副本（问题 #96）：每个文件都作为新文件写入、同步到磁盘并与从存储卡读取的内容进行核对。复制失败或内容不一致的文件会被移除，并报告为复制失败导入——因此“导入完成”意味着在格式化存储卡前副本完好——若名称已被占用会得到 -1、-2… 而不是被替换。
- 更快的导出和存储卡导入，对无法重建的内容提供同等保护（问题 #134）：导出、渲染结果和截图仍会写入临时文件并重命名到位，但不再强制刷入磁盘逐个进行——它们随时可以重新导出，而在 USB 硬盘或 NAS 上，逐文件同步曾占用了大量导出。目录、XMP 附属文件、设置、DNG、合并结果、智能预览以及导入产生的副本仍会同步。导入 → 复制 现在会根据扫描存储卡时取得的内容哈希校验每一份副本，而不是第三次读取存储卡（移动仍会在删除源文件前逐字节比较）；已更改的文件在“审阅导入”后在存储卡上发生的更改会被报告，而不会以过时信息导入。检查导出路径与图库原图核对时，若该路径下没有文件，不再扫描整个图库。
- 将元数据保存到App写入的 XMP 附属文件时，不再替换该文件（问题 #92）：LightCraft 会将其字段合入其中，其余部分（如该应用的显影设置和编辑历史）则逐字节保留。不是有效 XMP 的附属文件会先复制为 `<name>.xmp.bak-<时间>`。使用默认的主干命名时，RAW 和同名的 JPEG（`IMG_0001.CR3` + `IMG_0001.JPG`）不再共用一个附属文件：RAW 文件保留 `IMG_0001.xmp`，JPEG 则使用 `IMG_0001.JPG.xmp`。
- 保存中途失败（磁盘已满、网络共享断开）不再表现为图库损坏之后（问题 #101）：部分写入会在 LightCraft 重试前被截断，因此下次启动会重放所有变更。已包含此类片段的目录会完整加载。在目录日志无法写入时退出仍会将你排队的更改保存到关闭快照中。
- 目录具有格式版本（问题 #102）。打开旧版 LightCraft 创建的图库会自动升级；由由更新版本 LightCraft 写入的目录会被拒绝，提示“此图库由更新版本的 LightCraft 写入”，并保持保持不变——旧版本不再将其部分内容读取为损坏的日志。一旦此版本打开过某个图库，LightCraft 0.2.0 及更早版本会拒绝它（“不支持的格式 … v2”）。
- 控制端口（`--control`）在收到任何非 JSON 请求的内容时，会立即关闭连接（问题 #94）：网页发出的 HTTP 请求不再能在请求体中携带命令。每行长度上限为4 MiB，连接数上限为 16。
- 休眠的 NAS、断开的网络共享或正在启动的 USB 硬盘不再让窗口卡死（问题 #104）：原图是否存在会在工作线程上检查（网格缩略图、信息面板、照片菜单、“缺失照片）；导入（也支持拖放）、“查找缺失的照片”、“构建/丢弃智能预览”、“重命名预览”、“本地”文件夹树和自动导入也在工作线程上读取磁盘。导入进度窗口提供“取消”按钮。
- 浏览器版本（实验性）下的图库安全（问题 #107）：文件 → 备份图库… 会下载目录以及每张导入的照片打包为一个 zip，文件 → 从备份恢复图库… 可将其还原（当前图库会被保留）。保存失败（保存已满）现在会显示未保存警告并重试，无法保存的照片未添加，第二个标签页会显示提示而不是覆盖第一个，`?reset` 会先询问，页面会显示浏览器可能驱逐图库时。托管：示例缓存头不再将（未哈希的）文件标记为不可变，HOSTING.md 描述了实际构建方式。
- 来自 EOS 7D、50D、60D、550D、600D、1200D、1300D、5D Mark II 和 1D Mark IV（及其他传感器从绿蓝行开始的机型）不再偏洋红（问题 #85）：色彩滤镜布局会从每个文件中读取，而不是假设。
- 导出永远不会因为 GPU 而变黑（问题 #78）：GPU 渲染耗尽设备内存、超出 GPU 的缓冲区限制、遇到驱动错误或重置，或者恢复未完成的渲染会在 CPU 上重做——无论哪种方式，文件都是同一张图像。任务会发送给 GPU分小段发送，以免慢速集成 GPU 被其看门狗重置。`ui.inspect` → `perf`（`gpuReason`、`gpuFallback`）——帮助 → 系统信息 和 设置 → 性能 会说明为何未使用 GPU使用的后端（例如被跳过的软件适配器，如 llvmpipe），以及上次渲染为何回退。
- 缩略图缓存只会统计和删除自己的文件（问题 #98）：在包含已包含其他图片 `thumbs/` 文件夹的图库，在缓存清理时不再丢失这些图片。
- 设置文件绝不会被静默重置（问题 #103）：损坏的 `prefs.json`、`presets.json` 或 `view.json` 会被保留保存为 `<name>.corrupt-<时间>` 并会收到提示；无法读取的（如被其他程序锁定）则保持原样在本次会话中生效，而不会被默认值覆盖。应用设置（`ui.json`，记录你的图库）采用原子写入，并在你打开另一个图库时立即保存，而不仅仅在退出时。在退出时如果更改未能保存时，会再尝试一次，然后询问：再次尝试保存、仍要退出 或 取消。

## 2026-10-02

### 预设和配置文件
- 从其他编辑器导入预设：XMP 预设、经典 `.lrtemplate` 文件、来自手机应用的“DNG 预设”以及 `.zip`这些类别的合集——可一次导入整个文件夹，按包分组。预设中的蒙版会一并导入。
- Luminar 风格：`.lmp` 文件和 `.mplumpack` 合集可作为预设导入（按合集分组）；滑块在这里有对应项的一同导入，其余部分会列出。
- 新增 23 款内置预设：人像、风光、城市、美食、四季、复古和黑白调色。
- 导入 XMP 预设时，不再将内部记录字段（`Cluster`、`SortName`、`SupportsAmount2`、拍摄时白点、空的点颜色槽…）列为无法沿用的设置。
- 镜头配置文件开关处于关闭状态的预设，不再关闭 DNG 内置的镜头校正（iPhone ProRAW和其他带有内嵌畸变/暗角校正的文件），与该预设在其他软件中的效果一致。
- XMP 预设只有在同时具有主曲线和全部三个通道曲线时，才会应用其红色/绿色/蓝色曲线，与 Lightroom 相同：只有一个通道曲线（或没有主曲线）的预设不会更改各通道。
- 导入的 `.cube` LUT 配置文件会显示在“配置文件”菜单和配置文件浏览器中，按所在文件夹分组，重新启动后仍保留收藏状态（issue #328）。

### Library
- “最近删除”中的照片可以从应用中恢复：右键 → 恢复（或 永久删除），也位于照片菜单。胶片窗格也具有照片右键菜单。再次添加已在“最近删除”中的文件时，不再不再只是提示“已跳过重复项”：它会打开“最近删除”的侧边面板并选中该照片，然后说明如何恢复它、永久删除它，或重新导入。（若要重新开始编辑某张照片，可使用“重置编辑”，Cmd+Shift+R，保留照片并清除其编辑。）
- Canon CR3 文件显示其全尺寸内嵌 JPEG（如 EOS R6 Mark III 上的 6960 × 4640），而不是1620 × 1080 预览，并连同其元数据一起导入：拍摄时间、相机、镜头、曝光、GPS 和 XMP。它们的原始数据数据尚未解码，因此仍为仅预览。对于之前导入的 CR3，照片 → 从磁盘重新加载（现位于照片菜单和照片右键菜单）会获取全尺寸预览，并补全相机元数据缺失的内容，而不改动任何已设置的项目。
- “重命名照片”在仅更改字母大小写时绝不会覆盖另一张照片（问题 #95）：在大小写敏感卷（Linux、大小写敏感的 APFS）上，`img_1.JPG` 与 `IMG_1.JPG` 是不同照片，重命名后的照片会得到`img_1-1.JPG`；在大小写不敏感的卷上，大小写更改仍会生效。
- “重命名照片”会报告失败后无法移回的文件（问题 #105），例如网络共享断开时批处理中途：错误会列出它们（旧名 → 新名），图库指向其新名称（可撤销的部分重命名），因此不会有任何照片显示为缺失。重命名 RAW + JPEG 组合中的一张时，会复制它们共用的 `IMG_0001.xmp`，而不是拿走将其与另一个区分开（问题 #92）。“查找缺失的照片”也会按内容查找重命名的文件，优先内容匹配而不是同名同大小的相似文件，并且会跳过（并报告）无法区分的照片，而不是猜测。
- 重命名文件夹… 和 移动文件夹到…（本地）可以撤销和重做（问题 #97）：文件夹会在磁盘上移回原位，连同其照片和 XMP 附属文件随之移动，照片再次指向新位置。如果原位置已被占用，撤销操作会被拒绝，不会覆盖任何内容。
- 带规则编辑器的智能相册：匹配全部/任一/无、嵌套组、26 个字段。
- 快速收藏和目标相册（网格中按 B）、关键字组（⌥1–⌥9）、颜色标签组。
- 可同时按多个颜色标签筛选；“本地”中可展开的文件夹树。
- 导入：复制到任意文件夹、按天/按月/单文件夹、导入时重命名、元数据预设、复制为 DNG。
- 导入 → 移动：照片移入目标位置（文件夹结构和重命名规则与“复制”相同，例如`Photos/2026/20260114/20260114_001.jpg`）连同其 XMP 附属文件；每张原图只有在其复制完成后经过验证并入库。重复文件及失败的文件保持原位。
- 监视文件夹自动导入；转换为 DNG；复制；构建标准 / 1:1 / 智能预览。
- 导出文件名支持“重命名照片”的标记（{title}、{seq:2}、{date:%Y-%m-%d}…），并新增 {num}、{folder}、{lens}、{iso}、{rating}、{creator}。
- 信息面板、元数据预设和导出中包含版权状态、权利使用条款和版权信息 URL。
- 从轨迹记录自动标记：根据 GPX 轨迹记录中的 GPS 位置，按拍摄时间为照片添加定位。
- 无法保存到磁盘的更改（磁盘已满或已拔出）不再无声失败：命令会报告“已保存在内存中但未写入磁盘”，顶栏会显示警告，LightCraft 会持续重试，直到才能完成保存。
- 更小、更快的目录：你仅在“本地”中查看过（从未添加、评分或编辑）的照片，一旦其所在文件夹 30 天未被浏览——你的文件和附属文件会保留，浏览该文件夹时会重新显示它们在 设置 → 性能 中更改周期（或将其关闭）。
- 一个图库同时只能由一个程序打开（问题 #99）：打开 LightCraft 或 `lightcraft-cli` 已打开的图库时正在打开——在本机或共享该文件夹的其他电脑上——会说明是谁在打开（“已在 LightCraft 中打开（进程123（位于 studio-mac）"），而不是让双方同时写入、悄然丢弃彼此的编辑。崩溃绝不会让图库已锁定：该锁由操作系统持有，随程序退出而解除。
- 如果你的图库在启动时无法打开（被其他程序占用、无法读取、位于未连接的驱动器上，由更新版本 LightCraft 写入），LightCraft 会说明情况和原因，并提供 重试、选择其他图库…、继续不保存并退出（问题 #100）。它不再静默启动一个看似已重置图库的演示会话，退出时会丢失所有内容；临时会话会一直显示横幅，并且绝不会写入你的图库。

### Editing
- 可选的远程 SAM 3：原生编辑器保留在本地，通过 SSH 在 Mac 上运行“对象”、“描述”和细节推理。已保存的蒙版仍可离线渲染和导出。请参阅[远程 Metal 推理](ai-masks.md#remote-metal-inference)。
- AI 蒙版使用 SAM 3（蒙布局板中的“对象”和“描述”）：点按对象即可选中（⌥-点按会留下一个部分选中），或输入要选择的内容（“天空”、“红色汽车”、“汽车、道路”）；两者都可与其他蒙版组合，并具有“边缘”设置，并在后台获得更清晰的放大渲染。该模型以纯 Rust 在 LightCraft 内部运行并且绝不会让窗口卡死。它是可选的，不属于 LightCraft 的一部分（Meta 的 SAM 许可，约 3.4 GB）：首次使用 AI 蒙版时，LightCraft 会在下载前征询同意，显示进度，可取消和续传，并在使用前检查文件。蒙版会保留其选区，因此无需模型即可渲染和导出。
- 自动同步：编辑应用于每张选中的照片。自动黑白混合。自动版本。
- 颜色范围蒙版：点按照片取样。亮度范围：范围条、平滑度、亮度映射。
- ⌘-drag to straighten, ⇧G Guided Upright, a grid while transforming.
- Nikon NEF 从与相机自带 JPEG 匹配的色彩和色调外观开始，如同 Sony ARW，而不是灰暗、发绿的中间调渲染（问题 #150）；白平衡会相对于拍摄时的外观进行调整。12 位 NEF（如 D750、D780、D850、D7500、Z 50）不再近乎全黑或阴影死黑：其黑电平之前被以错误的单位读取。

### 查看与分享
- 幻灯片放映、第二窗口、全部元数据、系统信息。
- 在外部编辑器中编辑（⇧⌘E）：生成 16 位 TIFF 副本、与原图堆叠，返回后自动刷新。
- 有损 DNG 文件和智能预览会以 RAW 照片形式打开。
- 压缩的 Nikon NEF（无损和有损压缩，12 位和 14 位——如 D3200、D5100、D7000、D750、D850、Z 50）现在从原始数据而非相机内嵌 JPEG 进行显影，因此相机中设置的黑白或其他照片风格相机设置不再被固化进照片。已以“仅预览”方式导入的照片会在重新加载后切换。Nikon 分成两半、压缩方式不同的文件目前仍使用预览。）
- Panasonic 和 Leica 的 RAW 文件（RW2、RWL 及更早的 RAW 文件，DMC-LX1 至 DC-S1R II）在相机支持写入的每一种格式。此前大多数机身只能以仅预览方式打开：GH1–GH5，以及 G、GX、GF、GM、FZ、LX 系列TZ/ZS 系列、Leica D-Lux、V-Lux 和 C-Lux，以及 GH6、GH7、G9 II、S5 II 和 S9 一代。它们从色彩和色调外观与相机自带的 JPEG 相匹配，如同 Nikon 和 Sony 的 RAW 文件，并按设置的宽高比取景相机；已标记的传感器缺陷会被填充。`.rwl` 和 `.raw` 文件也可导入。已以“仅预览”方式导入的照片会在重新加载后切换。
- 约 2017 年之前的 Sony ARW（RX100、RX100 II–V、RX10、NEX、SLT、ILCE-6000、A7 / A7 II / A7R II 及其同类文件）不再显示亮绿色（问题 #148）：其拍摄时的白平衡和黑电平会从文件（Sony 在这些机身上仅将数据保存在加密的制造商注释数据中），右侧几列填充像素边缘被裁掉，且“12 位未压缩”文件不再被截断。RX100 系列渲染效果与与相机自带的 JPEG 相匹配。
