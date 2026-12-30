// Optional authoring utility. The binary build only needs the checked-in .ico.
// Node 24 + sharp 0.35.5. The supplied destination folder must be new.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const sharp = require('sharp');
const source = fs.readFileSync(path.join(__dirname, 'GridDesk.svg'), 'utf8');
const sizes = [16,20,24,28,32,36,40,44,48,56,60,64,72,80,88,96,112,128,160,192,256];

// At small sizes, hint the front card and its two gutters on the pixel grid.
// Each row is [left,top,right,bottom, col1Start,col1End,col2Start,col2End,
//             row1Start,row1End,row2Start,row2End].
const grid = new Map([
  [16, [2,4,15,15, 4,8,9,13, 6,9,10,13]],
  [20, [3,5,19,19, 5,10,11,17, 7,11,12,17]],
  [24, [3,5,23,22, 6,12,14,20, 8,13,14,19]],
  [28, [4,6,27,26, 8,14,16,23, 10,15,17,22]],
  [32, [5,7,31,30, 9,16,18,27, 11,17,19,26]],
  [36, [5,8,34,33, 10,18,20,29, 13,19,21,28]],
  [40, [6,9,38,37, 11,20,23,33, 14,21,24,32]],
  [44, [6,10,42,41, 12,22,25,36, 16,24,27,35]],
  [48, [7,11,46,45, 13,24,27,40, 17,26,29,39]]
]);

function vector(n) {
  if (!grid.has(n)) return source.replace('width="256" height="256"', 'width="'+(n*4)+'" height="'+(n*4)+'"');
  const [x,y,x2,y2,a,b,c,d,e,f,g,h] = grid.get(n);
  const defs = source.slice(source.indexOf('<defs>'), source.indexOf('</defs>')+7);
  const back = source.match(/<rect [^>]+transform="rotate\([^"]+\)"\s*\/>/)[0];
  const rect = (x1,y1,x2,y2,r,fill) => '<rect x="'+x1+'" y="'+y1+'" width="'+(x2-x1)+'" height="'+(y2-y1)+'" rx="'+r+'" fill="'+fill+'"/>';
  const radius = n * 0.155;
  const rim = n <= 20 ? 0 : n <= 32 ? 0.45 : 0.55;
  const stroke = rim === 0 ? '' : '<rect x="'+(x+rim/2)+'" y="'+(y+rim/2)+'" width="'+(x2-x-rim)+'" height="'+(y2-y-rim)+'" rx="'+(radius-rim/2)+'" fill="none" stroke="#e5ffff" stroke-opacity=".63" stroke-width="'+rim+'"/>';
  return '<svg xmlns="http://www.w3.org/2000/svg" width="'+n+'" height="'+n+'" viewBox="0 0 '+n+' '+n+'">'
    + defs + '<g transform="scale('+(n/96)+')">'+back+'</g>'
    + rect(x,y,x2,y2,radius,'url(#b)') + stroke
    + rect(a,e,b,h,n/16,'url(#c)') + rect(c,e,d,f,n/19,'#D6F2FF')
    + rect(c,g,d,h,n/19,'url(#a)') + '</svg>';
}

async function build() {
  if (process.argv.length !== 3) throw new Error('Usage: node brand/build-icon.cjs NEW_OUTPUT_DIRECTORY');
  const output = process.argv[2];
  const directory = Buffer.alloc(6 + sizes.length * 16);
  directory.writeUInt16LE(1,2);
  directory.writeUInt16LE(sizes.length,4);
  const frames = [];
  let next = directory.length;
  for (const [i,n] of sizes.entries()) {
    const img = sharp(Buffer.from(vector(n))).ensureAlpha();
    const frame = await (grid.has(n) ? img : img.resize(n,n)).png({compressionLevel:9}).toBuffer();
    const b = 6 + i*16;
    directory[b] = directory[b+1] = n%256;
    directory.writeUInt16LE(1,b+4);
    directory.writeUInt16LE(32,b+6);
    directory.writeUInt32LE(frame.length,b+8);
    directory.writeUInt32LE(next,b+12);
    next += frame.length;
    frames.push(frame);
  }
  fs.mkdirSync(output);
  fs.writeFileSync(path.join(output,'GridDesk.ico'),Buffer.concat([directory,...frames]),{flag:'wx'});
  fs.writeFileSync(path.join(output,'icon.png'),frames.at(-1),{flag:'wx'});
  console.log('GridDesk: '+sizes.length+' RGBA frames, '+next+' bytes');
}
build().catch(err => { console.error(err.message); process.exitCode = 1; });
