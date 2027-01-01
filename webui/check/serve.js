import { serve } from './browser.js';

const [dir] = process.argv.slice(2);
const s = await serve(dir ? { dir, fake: false, port: Number(process.env.PORT || 0) } : { port: Number(process.env.PORT || 0) });
console.log(s.origin + '/' + (dir ? '' : '?scene=confirm&at=home.ready') + '\nCtrl-C ends it');
