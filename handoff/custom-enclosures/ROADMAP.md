# Custom enclosures and plate fit: roadmap

Source: qa-weird reports (hobby box, greenhouse, data center, LV main).

Done in the first PR:
- User enclosure list has wall thickness, IP code and kinds (steel, stainless IP66, outdoor polyester, wet area, hobby box, Ex e). Typed enclosures always get a wall (typed, or the material's planning value marked default) so heat and 3D run.
- Enclosure editor is one card per enclosure (fits 1366 wide).
- Planning size fallbacks by function (C, V, R, H, P, G) and transformers by kVA.
- Apply plate re-plans the preview. Plates larger than the enclosure inside are not offered.
- "Move N to a new cabinet" for devices that do not fit (copies plate and enclosure).

Next:
- IP and outdoor ambient (min, sun load) on `EnclosureSpec`, shown in heat inputs.
- New cabinet dialog survives opening the enclosure list (name typed is lost).
- "One cabinet per page group" bulk action for very large projects.
- Per-device editable guessed size.
