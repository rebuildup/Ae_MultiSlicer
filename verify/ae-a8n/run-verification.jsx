// run-verification.jsx — ae-a8n / manual ExtendScript procedure for the
// MultiSlicer old-vs-candidate real-AE verification (verify/ae-a8n/README.md).
//
// Reviewed, NOT executed in this environment (no AE host; NOT_RUN).
// ae-a8n drives this script on an isolated AE host with the old and the
// candidate plugin binaries installed one at a time.
//
// Prerequisites:
//   - A COPY of the legacy test project:  <caseDir>/MultiSlicer-legacy-project.aep
//     (created with the OLD binary; the original file is never modified)
//   - After Effects with exactly ONE of {old, candidate} MultiSlicer loaded
//   - Output dir writable: writes ae-a8n-report.json + rendered stills

(function () {
    var CASES = [
        // name, shift, width, slices, anchorX, anchorY, angle, seed
        ["d8_default", 12.0, 100, 10, 50, 50, 0, 0],
        ["d8_seed_alt", -15.0, 100, 25, 16, 10, 5, 1234],
        ["d8_min_slices", 9.0, 100, 2, 16, 10, 15, 77],
        ["d8_many_slices", 20.0, 100, 500, 16, 10, -30, 42],
        ["d8_rot90", 8.0, 100, 16, 16, 10, 90, 5],
        ["d8_partial_width", 0.0, 40, 7, 16, 10, 0, 3],
        ["d8_transparent", 25.0, 80, 8, 16, 10, 10, 88],
        ["d16_small_shift", 0.5, 100, 100, 16, 10, 45, 11]
    ];

    var report = {
        host: app.version,
        os: $.os,
        cases: [],
        errors: []
    };

    function setParam(fx, idx, value) {
        var p = fx.property(idx);
        if (p === null) { throw new Error("property " + idx + " missing"); }
        p.setValue(value);
    }

    function renderAndExport(comp, outPrefix) {
        // add comp to render queue, render a single frame, write PNG 16bpc-ish
        var rq = app.project.renderQueue;
        var item = rq.items.add(comp);
        var om = item.outputModule(1);
        om.file = new File(outPrefix + ".psd"); // PSD 16bpc keeps depth
        item.renderSetting("Output Module").template = ""; // defaults
        item.timeSpanStart = 0;
        item.timeSpanDuration = comp.frameDuration;
        rq.render();
        item.remove();
    }

    try {
        var proj = app.open(new File(app.project.file ? app.project.file.fsName : ""));
        report.opened_project = app.project.file !== null ? app.project.file.fsName : "(untitled)";

        var comp = null;
        for (var i = 1; i <= app.project.numItems; i++) {
            var it = app.project.item(i);
            if (it instanceof CompItem) { comp = it; break; }
        }
        if (comp === null) { throw new Error("no comp found in project copy"); }

        // 1) value readback on the legacy project's existing instance
        var fx = null;
        for (var l = 1; l <= comp.numLayers; l++) {
            var lay = comp.layer(l);
            var eff = lay.property("ADBE Effect Parade");
            if (eff !== null && eff.numProperties > 0) {
                fx = eff.property(1);
                break;
            }
        }
        if (fx === null) { throw new Error("MultiSlicer instance not found in project copy"); }

        var readback = {};
        var NAMES = { 1: "shift", 2: "width", 3: "slices", 4: "anchor", 5: "angle", 6: "seed" };
        for (var pi = 1; pi <= 6; pi++) {
            readback[NAMES[pi]] = fx.property(pi).value;
        }
        report.readback = readback;
        report.num_properties = fx.numProperties; // expect 7 per contract

        // 2) per-case renders
        for (var c = 0; c < CASES.length; c++) {
            var cs = CASES[c];
            setParam(fx, 1, cs[1]);  // Shift
            setParam(fx, 2, cs[2]);  // Width
            setParam(fx, 3, cs[3]);  // Number of Slices
            var anchor = fx.property(4).value; // [x, y] as point
            fx.property(4).setValue([cs[4], cs[5]]);
            setParam(fx, 5, cs[6]);  // Angle (degrees)
            setParam(fx, 6, cs[7]);  // Seed
            var outPrefix = Folder.temp.fsName + "/" + cs[0];
            renderAndExport(comp, outPrefix);
            report.cases.push({ case: cs[0], rendered: true, output: outPrefix + ".psd" });
        }
    } catch (e) {
        report.errors.push(String(e));
    }

    // write report
    var f = new File(Folder.temp.fsName + "/ae-a8n-report.json");
    f.open("w");
    f.write(JSON.stringify(report, null, 2));
    f.close();
})();
