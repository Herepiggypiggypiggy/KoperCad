# Heat interior (QA weird runs)

- Heat no longer dead-ends when no inside size is stored: the plate size and 250 mm depth are used, labelled "estimate" with a pointer (novo-thermal bridge, `interior_assumed`).
- Wall thickness is stored (`wall_thickness_mm`, Cabinet > Inside and door) and read by the bridge.
- Apply in Inside and door sits above the fields (was below the fold at 1366x768).
- Size the enclosure: "Use <enclosure>" stores plate, inside size and wall in one undo step; "Loss: not known yet" instead of 0 W; "Power loss missing" rows to type a loss per device.
- Heat panel: a "?" says where to set power loss.
Not done: bulk +FIELD marking, heat result persistence after reopen.
