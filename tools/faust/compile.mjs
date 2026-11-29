#!/usr/bin/env node
// Compiles Faust source to a wasm module plus its JSON description.
//
//   node compile.mjs build <in.dsp> <out_dir> <name> [faust args...]
//       writes <out_dir>/<name>.wasm and <out_dir>/<name>.json; a compile error goes to
//       stderr with exit code 1.
//   node compile.mjs serve
//       reads one JSON request per line on stdin: {"id", "name", "code", "args"?, "out_dir"}
//       and answers one JSON line: {"id", "ok", "error"?, "ms"}. Keeps the compiler loaded,
//       so a compile costs milliseconds instead of a process start.
//   node compile.mjs libs <out_dir>
//       writes the Faust standard libraries (.lib files) bundled with the compiler.
//   node compile.mjs version
import fs from "node:fs";
import path from "node:path";
import readline from "node:readline";
import { fileURLToPath } from "node:url";
import { instantiateFaustModuleFromFile, LibFaust, FaustCompiler } from "./node_modules/@grame/faustwasm/dist/esm/index.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const libfaustJs = path.join(here, "node_modules/@grame/faustwasm/libfaust-wasm/libfaust-wasm.js");

async function loadCompiler() {
    // The emscripten loader prints to stdout; `serve` needs stdout for replies only.
    const log = console.log;
    console.log = (...a) => console.error(...a);
    const module = await instantiateFaustModuleFromFile(libfaustJs);
    console.log = log;
    const libFaust = new LibFaust(module);
    return new FaustCompiler(libFaust);
}

/** Compile one program. Returns {ok, error}. */
async function compileOne(compiler, name, code, args, outDir) {
    let factory = null;
    let error = "";
    try {
        factory = await compiler.createMonoDSPFactory(name, code, args);
    } catch (e) {
        error = String(e && e.message ? e.message : e);
    }
    if (!factory) {
        return { ok: false, error: (compiler.getErrorMessage() || error || "compile failed").trim() };
    }
    fs.mkdirSync(outDir, { recursive: true });
    fs.writeFileSync(path.join(outDir, `${name}.wasm`), factory.code);
    fs.writeFileSync(path.join(outDir, `${name}.json`), factory.json);
    try {
        compiler.deleteDSPFactory(factory);
    } catch {
        /* older factories are freed with the process */
    }
    return { ok: true };
}

const [mode, ...rest] = process.argv.slice(2);

if (mode === "version") {
    const compiler = await loadCompiler();
    console.log(compiler.version());
} else if (mode === "build") {
    const [input, outDir, name, ...faustArgs] = rest;
    if (!input || !outDir || !name) {
        console.error("usage: compile.mjs build <in.dsp> <out_dir> <name> [faust args...]");
        process.exit(2);
    }
    const code = fs.readFileSync(input === "-" ? 0 : input, "utf8");
    const compiler = await loadCompiler();
    const r = await compileOne(compiler, name, code, faustArgs.join(" "), outDir);
    if (!r.ok) {
        console.error(r.error);
        process.exit(1);
    }
} else if (mode === "serve") {
    const compiler = await loadCompiler();
    process.stdout.write(JSON.stringify({ ready: true, version: compiler.version() }) + "\n");
    const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
    for await (const line of rl) {
        if (!line.trim()) continue;
        let req;
        try {
            req = JSON.parse(line);
        } catch (e) {
            process.stdout.write(JSON.stringify({ ok: false, error: `bad request: ${e.message}` }) + "\n");
            continue;
        }
        const t0 = performance.now();
        const r = await compileOne(compiler, req.name || "block", req.code || "", req.args || "", req.out_dir);
        process.stdout.write(JSON.stringify({ id: req.id, ...r, ms: Math.round(performance.now() - t0) }) + "\n");
    }
} else if (mode === "libs") {
    const [outDir] = rest;
    if (!outDir) {
        console.error("usage: compile.mjs libs <out_dir>");
        process.exit(2);
    }
    const compiler = await loadCompiler();
    const FS = compiler.fs();
    fs.mkdirSync(outDir, { recursive: true });
    let count = 0;
    const walk = (dir) => {
        for (const entry of FS.readdir(dir)) {
            if (entry === "." || entry === "..") continue;
            const p = `${dir}/${entry}`;
            let stat;
            try {
                stat = FS.stat(p);
            } catch {
                continue;
            }
            if (FS.isDir(stat.mode)) walk(p);
            else if (entry.endsWith(".lib")) {
                fs.writeFileSync(path.join(outDir, entry), FS.readFile(p));
                count += 1;
            }
        }
    };
    walk("/usr");
    console.log(`${count} library files written to ${outDir}`);
} else {
    console.error("usage: compile.mjs build|serve|libs|version ...");
    process.exit(2);
}
