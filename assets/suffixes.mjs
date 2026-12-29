// Writes assets/suffixes.bin from the Public Suffix List (publicsuffix.org, MPL 2.0): node assets/suffixes.mjs
// Three groups, each a count and then sorted hashes, all of 32 bits: names under which anybody can have a
// site ("co.uk"), names whose every child is one ("*.ck"), and the children that are not ("!www.ck").
import { writeFileSync } from 'node:fs';
import { domainToASCII } from 'node:url';
// The same as `hashes` in src/shield.rs: FNV-1a from the end of the name, folded to 32 bits.
const hash = s => { let h = 0xcbf29ce484222325n; for (const b of Buffer.from(s).reverse()) h = ((h ^ BigInt(b)) * 0x100000001b3n) & 0xffffffffffffffffn; return Number((h >> 32n) ^ (h & 0xffffffffn)); };
const list = await (await fetch('https://publicsuffix.org/list/public_suffix_list.dat')).text(), all = [new Set(), new Set(), new Set()];
for (const line of list.split('\n')) {
  const rule = line.trim().split(/\s/)[0]; if (!rule || rule.startsWith('//')) continue;
  const [kind, name] = rule.startsWith('*.') ? [1, rule.slice(2)] : rule.startsWith('!') ? [2, rule.slice(1)] : [0, rule];
  all[kind].add(hash(domainToASCII(name)));
}
if (all[0].size < 5000) throw Error('that was not the list');
writeFileSync(new URL('suffixes.bin', import.meta.url), Buffer.concat(all.map(s => Buffer.from(Uint32Array.from([s.size, ...[...s].sort((a, b) => a - b)]).buffer))));
console.log(all.map(s => s.size).join(' '));
