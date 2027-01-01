import { spawnSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const repo = realpathSync(join(dirname(fileURLToPath(import.meta.url)), '../..'));
const web = join(repo, 'web');

export function cargo(args, cwd, what, env = process.env) {
  const r = spawnSync(process.env.CARGO || 'cargo', args, { cwd, env, encoding: 'utf8', maxBuffer: 1 << 26 });
  if (r.status !== 0) throw new Error(what + ' does not build:\n' + (r.stderr || r.error) + (r.stdout || ''));
  return r.stdout;
}
/* The core as it goes into a package, made from `web/` by its own program, so that the same source gives the same bytes
   wherever it lies. CARGO names another cargo. */
export function build() {
  const said = cargo(['run', '--release', '--locked', '-p', 'eravon-web-drive', '--bin', 'eravon-web-build', '--', '--into', join(web, 'target/pack')], web, 'the core', { ...process.env, CARGO_TARGET_DIR: join(web, 'target/fix') });
  return readFileSync(/^(.*\.wasm) \d+ bytes$/m.exec(said)[1]);
}
/* For the checks: CORE names a module built already. */
export const module = () => (process.env.CORE ? readFileSync(process.env.CORE) : build());
