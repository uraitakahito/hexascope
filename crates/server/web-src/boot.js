// 画面（WebAssembly）を起こす。hexascope.js と hexascope_bg.wasm は、画面の crate を build した物（ci/build-web.sh）。
// 起こす前に、画面の言語を決めて <html lang> に書く（決めはここの 1 か所だけ。画面は起きた時に <html lang> を読む）:
// URL の #lang=ja・#lang=en があればそれ（同じ名が 2 度在れば後の物。読めない値は読み飛ばす）。無ければ、ブラウザの言語
// （navigator.language）が ja で始まれば日本語、ほかは英語。
// 起こせなかった時（画面がまだ build されていない・ブラウザが WebAssembly を動かせない など）は、訳をその言語の字で出し、
// body の data-state を error にする。
import init, { WebHandle } from './hexascope.js';

const LANGS = ['ja', 'en'];
const CANNOT_START = { ja: '画面を起こせません', en: 'Cannot start the screen' };

function chooseLang(hash, browser) {
  let chosen = null;
  for (const pair of hash.replace(/^#/, '').split('&')) {
    const at = pair.indexOf('=');
    if (at >= 0 && pair.slice(0, at) === 'lang' && LANGS.includes(pair.slice(at + 1))) {
      chosen = pair.slice(at + 1);
    }
  }
  return chosen ?? ((browser ?? '').toLowerCase().startsWith('ja') ? 'ja' : 'en');
}

const lang = chooseLang(location.hash, navigator.language);
document.documentElement.lang = lang;

const canvas = document.getElementById('screen');
try {
  await init();
  const handle = new WebHandle();
  await handle.start(canvas);
} catch (error) {
  console.error(error);
  canvas.hidden = true;
  const message = document.getElementById('message');
  message.textContent = `${CANNOT_START[lang]}: ${error?.message ?? error}`;
  message.hidden = false;
  document.body.dataset.state = 'error';
}
