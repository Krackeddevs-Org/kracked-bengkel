// Puts the edited widgets, theme and icons back into Bengkel.html, and builds the
// separate template pack page that some browser tests open. Needs Python 3.9 or newer.
'use strict';
const {spawnSync}=require('node:child_process'),path=require('node:path');
const root=path.join(__dirname,'..'),builder='docs/template-packs/build.py';
const run=(python,args,stdio)=>spawnSync(python,args,{cwd:root,stdio,env:{...process.env,PYTHONDONTWRITEBYTECODE:'1'}});
// Windows can have a "python3" that only opens the Store, so ask each one for its version.
const python=['python3','python','py'].find(name=>run(name,['-c','import sys; sys.exit(sys.version_info < (3, 9))'],'ignore').status===0);
if(!python){console.error('Install Python 3.9 or newer, then run this again.');process.exit(1)}
for(const args of [['Bengkel.html','Bengkel.html','--integrated'],['Bengkel.html','docs/template-packs.html']]){
  const {status}=run(python,[builder,...args],'inherit');
  if(status)process.exit(status);
}
console.log('Built Bengkel.html and docs/template-packs.html');
