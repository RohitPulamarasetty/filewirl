// A deterministic catalogue of genuinely different capabilities for search
// scale tests: other file families, each with its own verbs, formats and
// qualifiers, so titles, descriptions and keywords differ the way a real
// catalogue's would. Copies of today's tools would only measure repetition.
const families = [
  { group: "Audio", noun: "audio", formats: ["mp3", "wav", "flac", "aac", "ogg", "opus", "m4a", "aiff"],
    actions: [["Trim", "Cut the start or end of"], ["Normalise loudness of", "Even out the volume of"], ["Fade in", "Fade in the start of"], ["Fade out", "Fade out the end of"], ["Change speed of", "Play faster or slower"], ["Change pitch of", "Shift the key of"], ["Remove silence from", "Drop quiet gaps in"], ["Mix", "Layer several tracks of"], ["Split by silence", "Cut at pauses in"], ["Reverse", "Play backwards"], ["Re-encode", "Change the bitrate of"], ["Tag", "Edit artist and album tags of"], ["Denoise", "Reduce hiss in"], ["Loop", "Repeat seamlessly"]] },
  { group: "Video", noun: "video", formats: ["mp4", "mov", "mkv", "webm", "avi", "m4v"],
    actions: [["Trim", "Cut the start or end of"], ["Crop frame of", "Cut the edges of"], ["Mute", "Remove the sound track of"], ["Extract audio from", "Save the sound of"], ["Make clip from", "Export a short part of"], ["Stabilise", "Steady shaky"], ["Burn subtitles into", "Draw captions onto"], ["Change frame rate of", "Convert the fps of"], ["Concatenate", "Join several"], ["Re-encode", "Change the codec of"], ["Snapshot", "Save a still from"], ["Speed up", "Make a timelapse of"], ["Reverse", "Play backwards"], ["Letterbox", "Fit to another aspect ratio"]] },
  { group: "Archives", noun: "archive", formats: ["zip", "tar", "7z", "gz", "xz", "zst"],
    actions: [["Create", "Pack files into"], ["Extract", "Unpack files from"], ["List", "Show the contents of"], ["Test", "Check the integrity of"], ["Split", "Cut into volumes"], ["Encrypt", "Password protect"], ["Repack", "Change the compression of"], ["Update", "Add files to"]] },
  { group: "Documents", noun: "document", formats: ["docx", "odt", "rtf", "md", "txt", "html", "epub"],
    actions: [["Convert", "Save in another format"], ["Count words in", "Count words and characters in"], ["Find and replace in", "Replace text across"], ["Merge", "Join several"], ["Outline", "List the headings of"], ["Clean", "Remove tracked changes from"], ["Translate line endings in", "Fix line breaks in"], ["Spellcheck", "Find spelling mistakes in"]] },
  { group: "Spreadsheets", noun: "spreadsheet", formats: ["xlsx", "ods", "csv", "tsv"],
    actions: [["Sort rows of", "Order the rows of"], ["Deduplicate rows in", "Drop repeated rows in"], ["Join sheets of", "Combine the sheets of"], ["Pivot", "Summarise columns of"], ["Filter", "Keep matching rows of"], ["Transpose", "Swap rows and columns of"], ["Split sheets of", "Save each sheet of"]] },
  { group: "Data", noun: "data", formats: ["json", "yaml", "toml", "xml", "ndjson"],
    actions: [["Validate", "Check the syntax of"], ["Pretty-print", "Indent"], ["Minify", "Remove whitespace from"], ["Query", "Select fields from"], ["Diff", "Show differences between"], ["Flatten", "Turn nested keys into columns of"], ["Sort keys of", "Order the keys of"]] },
  { group: "Fonts", noun: "font", formats: ["ttf", "otf", "woff", "woff2"],
    actions: [["Subset", "Keep only used glyphs of"], ["Inspect", "List glyphs and names of"], ["Rename", "Change the family name of"], ["Hint", "Improve screen rendering of"]] },
  { group: "3D models", noun: "model", formats: ["obj", "stl", "gltf", "ply", "fbx"],
    actions: [["Decimate", "Reduce polygons of"], ["Inspect", "Show size and materials of"], ["Repair", "Close holes in"], ["Centre", "Move to the origin"], ["Scale", "Change units of"]] },
  { group: "Maps", noun: "map", formats: ["geojson", "kml", "gpx", "shp", "csv"],
    actions: [["Simplify", "Reduce points in"], ["Merge tracks of", "Join routes in"], ["Reproject", "Change coordinates of"], ["Measure", "Measure distance in"], ["Clip", "Keep an area of"]] },
  { group: "Subtitles", noun: "subtitle", formats: ["srt", "vtt", "ass", "sub"],
    actions: [["Shift timing of", "Move all cues of"], ["Fix overlaps in", "Repair timing of"], ["Strip styling from", "Remove formatting from"], ["Merge", "Join"]] },
  { group: "Email", noun: "mailbox", formats: ["eml", "mbox", "msg"],
    actions: [["Extract attachments from", "Save the attachments of"], ["Split", "Save each message of"], ["Search", "Find messages in"]] },
];
const qualifiers = ["", "losslessly", "in batch", "with preview", "for sharing", "for archiving", "for the web", "for printing", "quickly", "precisely", "by schedule", "from a folder", "keeping originals", "with presets", "for accessibility", "for streaming", "for podcasts", "for slides", "for phones", "for tablets", "for television", "for e-readers", "for analysis", "for backups", "for review", "for teams", "for students", "for developers", "for designers", "for editors"];

/** `count` distinct tools, the same every run. */
export function syntheticCatalogue(count) {
  const tools = [];
  for (const q of qualifiers)
    for (const fam of families)
      for (const [verb, gloss] of fam.actions)
        for (const fmt of fam.formats) {
          if (tools.length >= count) return tools;
          const id = `${fam.noun}-${verb}-${fmt}-${q}`.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/-+$/, "");
          tools.push({
            id,
            title: `${verb} ${fmt.toUpperCase()} ${fam.noun}${q ? ` ${q}` : ""}`,
            description: `${gloss} ${fmt.toUpperCase()} ${fam.noun} files${q ? ` ${q}` : ""}.`,
            group: fam.group,
            keywords: `${fam.noun} ${fmt} ${verb.toLowerCase()} ${q}`.trim(),
            input_formats: [fmt],
          });
        }
  return tools;
}
