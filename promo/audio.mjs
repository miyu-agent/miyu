#!/usr/bin/env node
// 用 bibibobo 给每句字幕配音：每个字在它出现在画面上的那一刻响一声。
// 音高、口型、语气规则都照 bibibobo.js 的 synth()，只是把每个字放到时间线指定的时刻。
import {readFileSync, writeFileSync} from 'node:fs';
import {voice, toWav, hash, VOICES} from './bibibobo.js';

const here = new URL('.', import.meta.url);
const tl = JSON.parse(readFileSync(new URL('timeline.json', here)));
const sr = 44100;
const out = new Float32Array(Math.ceil(tl.dur * sr));
let n = 0;
for (const l of Object.values(tl.lines)) {
  const v = VOICES[l.voice];
  const ask = /[？?]$/.test(l.text), shout = /[！!]/.test(l.text), sad = /(……|\.\.\.|…)$/.test(l.text);
  l.tokens.forEach((w, i) => {
    const last = i === l.tokens.length - 1;
    const m = v.scale[hash(w) % v.scale.length] + (shout ? 3 : 0) - (sad ? 3 : 0);
    const d = Math.min(l.step * v.hold, v.maxDur) + (last && (ask || shout || sad) ? 0.1 : 0);
    voice(out, sr, l.tok_t[i], m, d, v, last && ask ? 5 : last && sad ? -4 : last ? v.fall : 0, hash(w));
    n++;
  });
}
for (let i = 0; i < out.length; i++) out[i] = Math.tanh(out[i] * 2.4);
writeFileSync(new URL('blips.wav', here), toWav(out, sr));
console.log(`blips.wav：${n} 声，${tl.dur} 秒`);
