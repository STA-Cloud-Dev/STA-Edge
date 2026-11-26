// Emit the edited lockfile; PowerShell collects all outputs before committing writes.
const fs = require('node:fs');
const [, , path, version] = process.argv;
if (!/^\d+\.\d+\.\d+$/.test(version ?? '')) throw new Error('Invalid version');
const lock = JSON.parse(fs.readFileSync(path, 'utf8').replace(/^\uFEFF/, ''));
lock.version = version;
if (lock.packages?.['']) lock.packages[''].version = version;
process.stdout.write(JSON.stringify(lock, null, 2) + '\n');
