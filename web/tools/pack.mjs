// The web engine as an npm package, for a release (tools/release.sh): its TypeScript as it is, the core's
// WebAssembly (npm run wasm) and shared/look.json, without the tests and dev pages, packed into
// ../dist/liftradar-engine-web-<version>.tgz. An app installs it from the release's URL and builds it with
// its own Vite, with unplugin-typegpu and vite-plugin-wasm (see the README).
//   npm run pack -- 0.1.0
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const web = join(dirname(fileURLToPath(import.meta.url)), '..');
const version = process.argv[2];
if (!/^\d+\.\d+\.\d+(-[\w.]+)?$/.test(version ?? '')) throw new Error('pack: give the version, e.g. npm run pack -- 0.1.0');

execFileSync('npm', ['run', 'wasm', '--silent'], { cwd: web, stdio: 'inherit' });
const out = join(web, 'dist-package');
rmSync(out, { recursive: true, force: true });
mkdirSync(out);
const skip = (path) => {
  const rel = relative(join(web, 'src'), path);
  return /\.test\.ts$/.test(rel) || rel === 'dev' || rel === 'core/fixtureFiles.ts' || rel === 'core/ski/fixtures';
};
cpSync(join(web, 'src'), join(out, 'src'), { recursive: true, filter: (path) => !skip(path) });
cpSync(join(web, '../shared/look.json'), join(out, 'look.json'));
// look.ts reads shared/look.json beside the repo's web/; in the package it's beside src/.
const look = join(out, 'src/animation/look.ts');
const text = readFileSync(look, 'utf8');
if (!text.includes("from '../../../shared/look.json'")) throw new Error('pack: look.ts no longer imports shared/look.json');
writeFileSync(look, text.replace("from '../../../shared/look.json'", "from '../../look.json'"));
if (!existsSync(join(out, 'src/core/wasm/core.js'))) throw new Error('pack: no WebAssembly, npm run wasm failed');

const own = JSON.parse(readFileSync(join(web, 'package.json'), 'utf8'));
const pkg = {
  name: own.name,
  version,
  description: own.description,
  type: 'module',
  license: 'UNLICENSED',
  // The app's way in ('.', the player, typed by the engine's API) and the parts an app reaches for itself.
  exports: {
    '.': { types: './src/animation-api.d.ts', default: './src/animation/player.ts' },
    './api': { types: './src/animation-api.d.ts' },
    './viewer': './src/viewer.ts',
    './animation/*': './src/animation/*.ts',
    './core/ski': './src/core/ski/index.ts',
    './core/*': './src/core/*.ts',
    './wasm': './src/core/wasm/core.js',
    './look.json': './look.json',
  },
  dependencies: own.dependencies,
};
writeFileSync(join(out, 'package.json'), `${JSON.stringify(pkg, null, 2)}\n`);
const dist = join(web, '../dist');
mkdirSync(dist, { recursive: true });
const file = execFileSync('npm', ['pack', '--silent', '--pack-destination', dist], { cwd: out, encoding: 'utf8' }).trim();
const named = `liftradar-engine-web-${version}.tgz`;
execFileSync('mv', [join(dist, file), join(dist, named)]);
console.log(join('dist', named));
