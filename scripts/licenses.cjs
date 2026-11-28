// Collect notices from the installed, locked dependency sources; do not infer
// that the project's MIT license re-licenses any third-party component.
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const zlib = require('node:zlib');
const root = path.resolve(__dirname, '..');
const out = path.join(root, 'licenses');
const rows = [];
const texts = new Map();
const read = p => fs.readFileSync(p, 'utf8').replace(/^\uFEFF/, '');
const json = p => JSON.parse(read(p));
const licenseName = /^(?:licen[sc]e|copying|copyright|notice)(?:[._-].*)?$/i;
function addText(text) {
  text = text.replace(/\r\n/g, '\n').trim() + '\n';
  const hash = crypto.createHash('sha256').update(text).digest('hex');
  texts.set(hash, text);
  return `licenses/texts/${hash}.txt`;
}
function filesIn(directory, depth = 0) {
  if (!fs.existsSync(directory)) return [];
  const result = [];
  for (const e of fs.readdirSync(directory, {withFileTypes:true})) {
    const p = path.join(directory,e.name);
    if (e.isFile() && licenseName.test(e.name)) result.push(p);
    else if (e.isDirectory() && depth < 3 && /^(?:licen[sc]es?|third.party|vendor|licenses-used)$/i.test(e.name)) result.push(...filesIn(p,depth+1));
  }
  return result;
}
function add(row, directory) {
  row.texts = directory ? filesIn(directory).map(p=>addText(read(p))) : [];
  rows.push(row);
}
function zipNotices(file) {
  const data = fs.readFileSync(file);
  let end = data.length - 22;
  while (end >= Math.max(0,data.length-65558) && data.readUInt32LE(end)!==0x06054b50) end--;
  if (end < 0) throw Error(`Invalid dependency archive: ${file}`);
  const count=data.readUInt16LE(end+10), start=data.readUInt32LE(end+16);
  let offset=start;
  const result=[];
  for(let i=0;i<count;i++) {
    if(data.readUInt32LE(offset)!==0x02014b50) throw Error(`Invalid ZIP directory: ${file}`);
    const method=data.readUInt16LE(offset+10), size=data.readUInt32LE(offset+20);
    const length=data.readUInt16LE(offset+28), extra=data.readUInt16LE(offset+30), comment=data.readUInt16LE(offset+32);
    const name=data.subarray(offset+46,offset+46+length).toString('utf8');
    const local=data.readUInt32LE(offset+42);
    if(licenseName.test(path.posix.basename(name)) && !name.endsWith('/')) {
      const content=local+30+data.readUInt16LE(local+26)+data.readUInt16LE(local+28);
      const bytes=data.subarray(content,content+size);
      const text=(method===8?zlib.inflateRawSync(bytes):method===0?bytes:null);
      if(!text)throw Error(`Unsupported compression for license: ${file}`);
      result.push(addText(text.toString('utf8')));
    }
    offset+=46+length+extra+comment;
  }
  return result;
}
function cacheFiles(dir) {
  if(!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir,{withFileTypes:true}).flatMap(e=>e.isDirectory()?fs.readdirSync(path.join(dir,e.name)).map(n=>path.join(dir,e.name,n)):[]);
}
async function download(url) {
  const response=await fetch(url, {signal:AbortSignal.timeout(30000)});
  if(!response.ok) throw Error(`${response.status}: ${url}`);
  return response.text();
}
async function pomLicenses(xml, depth=0) {
  const own=xml.match(/<licenses>([\s\S]*?)<\/licenses>/)?.[1];
  if(own)return own;
  if(depth>=8)return '';
  const parent=xml.match(/<parent>([\s\S]*?)<\/parent>/)?.[1];
  if(!parent)return '';
  const value=name=>parent.match(new RegExp(`<${name}>([^<]+)</${name}>`))?.[1]?.trim();
  const group=value('groupId'), name=value('artifactId'), version=value('version');
  if(![group,name,version].every(v=>v&&/^[A-Za-z0-9_.-]+$/.test(v)))return '';
  const file=`${group.replace(/\./g,'/')}/${name}/${version}/${name}-${version}.pom`;
  for(const base of ['https://repo.maven.apache.org/maven2/','https://dl.google.com/dl/android/maven2/']) {
    try { return await pomLicenses(await download(base+file),depth+1); } catch {}
  }
  return '';
}
async function main() {
  const seen=new Set();
  for(const name of ['licenses-windows.json','licenses-android.json']) {
    for(const p of json(path.join(root,'.tools',name)).packages) {
      if(!p.source || seen.has(`${p.name}@${p.version}`))continue;
      seen.add(`${p.name}@${p.version}`);
      add({ecosystem:'Cargo',name:p.name,version:p.version,license:p.license||'UNKNOWN',authors:p.authors||[],repository:p.repository||'',source:`https://crates.io/api/v1/crates/${p.name}/${p.version}/download`},path.dirname(p.manifest_path));
    }
  }
  for(const [relative,p] of Object.entries(json(path.join(root,'windows/package-lock.json')).packages)) {
    if(!relative)continue;
    const dir=path.join(root,'windows',relative);
    if(!fs.existsSync(path.join(dir,'package.json')))continue; // optional packages for other operating systems are not installed
    const meta=json(path.join(dir,'package.json'));
    add({ecosystem:'npm',name:meta.name,version:meta.version,license:typeof meta.license==='string'?meta.license:meta.license?.type||'UNKNOWN',authors:[typeof meta.author==='string'?meta.author:meta.author?.name||''].filter(Boolean),repository:typeof meta.repository==='string'?meta.repository:meta.repository?.url||'',source:`https://registry.npmjs.org/${meta.name}/-/${meta.name.split('/').pop()}-${meta.version}.tgz`},dir);
  }
  const android=json(path.join(root,'.tools/licenses-android-runtime.json'));
  for(const p of android) {
    const cached=cacheFiles(path.join(p.cacheRoot,p.group,p.name,p.version));
    let pom=cached.find(f=>f.endsWith('.pom'));
    let xml=pom?read(pom):'';
    const artifactPath=`${p.group.replace(/\./g,'/')}/${p.name}/${p.version}/${p.name}-${p.version}`;
    if(!xml) {
      for(const base of ['https://dl.google.com/dl/android/maven2/','https://repo.maven.apache.org/maven2/']) {
        try {xml=await download(base+artifactPath+'.pom'); break;} catch {}
      }
    }
    if(!xml)throw Error(`No publisher POM for ${p.group}:${p.name}:${p.version}`);
    const licenseBlock=await pomLicenses(xml);
    const names=[...licenseBlock.matchAll(/<name>([^<]+)<\/name>/g)].map(m=>m[1]);
    const ids=names.map(n=>/apache/i.test(n)?'Apache-2.0':/MIT/.test(n)?'MIT':/BSD/.test(n)?'BSD-3-Clause':n);
    const row={ecosystem:'Maven (Android runtime)',name:`${p.group}:${p.name}`,version:p.version,license:ids.join(' OR ')||'UNKNOWN',authors:[],repository:'',source:`https://repo.maven.apache.org/maven2/${artifactPath}-sources.jar`,texts:[]};
    if(p.group.startsWith('androidx.')||p.group.startsWith('com.android.'))row.source=`https://dl.google.com/dl/android/maven2/${artifactPath}-sources.jar`;
    for(const file of cached.filter(f=>/\.(aar|jar)$/.test(f)))row.texts.push(...zipNotices(file));
    rows.push(row);
  }
  const nsis=path.join(process.env.LOCALAPPDATA||'','tauri/NSIS');
  add({ecosystem:'Windows installer',name:'NSIS',version:'bundled toolchain',license:'Zlib; additional compression module licenses in COPYING',authors:['NSIS Contributors'],repository:'https://nsis.sourceforge.io/',source:'https://nsis.sourceforge.io/Download'},nsis);
  const ids=new Set();
  for(const row of rows) {
    if(row.license==='UNKNOWN')throw Error(`Missing license declaration: ${row.name}`);
    for(const token of row.license.match(/[A-Za-z0-9][A-Za-z0-9.-]*/g)||[]) {
      if(/^(?:MIT|MIT-0|Apache-2\.0|BSD-\d-Clause|ISC|Zlib|Unicode-3\.0|MPL-2\.0|OFL-1\.1|BlueOak-1\.0\.0|BSL-1\.0|0BSD|CC0-1\.0|Unlicense|CDLA-Permissive-2\.0|LGPL-2\.1-or-later|LLVM-exception)$/.test(token))ids.add(token);
    }
  }
  const standards={};
  for(const id of [...ids].sort()) {
    const url=`https://raw.githubusercontent.com/spdx/license-list-data/main/text/${id}.txt`;
    standards[id]=addText(await download(url));
  }
  rows.sort((a,b)=>`${a.ecosystem}:${a.name}:${a.version}`.localeCompare(`${b.ecosystem}:${b.name}:${b.version}`,'en'));
  fs.mkdirSync(path.join(out,'texts'),{recursive:true});
  for(const [hash,text]of texts)fs.writeFileSync(path.join(out,'texts',hash+'.txt'),text);
  fs.writeFileSync(path.join(out,'manifest.json'),JSON.stringify({scope:'Locked Cargo dependencies (all targets/features including build/test), installed npm dependencies, resolved Android runtime and NSIS. Tools downloaded for development are not redistributed as part of the application.',standards,components:rows},null,2)+'\n');
  const lines=['# Third-party notices','','STA Proxy Manager SSL original code is MIT-licensed. The components below retain their own licenses. This inventory includes build/test and cross-platform dependencies as well as runtime code; it does not claim all listed dependencies are shipped on every platform.','','Exact upstream license/notice files are preserved under `licenses/texts`; identical texts are deduplicated by SHA-256. Canonical SPDX texts supplement packages that do not ship a separate license file. Do not remove copyright notices from those texts. For source availability, see [SOURCE_CODE.md](SOURCE_CODE.md).','','| Ecosystem | Component | Version | Declared license | Upstream notices |','|---|---|---|---|---|'];
  for(const r of rows)lines.push(`| ${r.ecosystem} | [${r.name}](${r.source}) | ${r.version} | ${r.license.replaceAll('|','/')} | ${[...new Set(r.texts)].map((f,i)=>`[${i+1}](${f})`).join(', ')||'See declared license, publisher source and canonical SPDX text'} |`);
  lines.push('','## Standard license texts','',...[...Object.entries(standards)].map(([id,file])=>`- [${id}](${file})`),'','Microsoft Windows, WebView2, Android system services and SDK tools retain their vendor terms. Downloaded development tools (.tools) are not re-licensed by the application MIT license.');
  fs.writeFileSync(path.join(root,'THIRD_PARTY_NOTICES.md'),lines.join('\n')+'\n');
  console.log(`Generated ${rows.length} component records, ${texts.size} unique license texts. ${rows.filter(r=>!r.texts.length).length} records use publisher declarations/canonical texts instead of a bundled notice file.`);
}
main().catch(error=>{console.error(error.message);process.exitCode=1;});
