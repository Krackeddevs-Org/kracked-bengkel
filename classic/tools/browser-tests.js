// Runs every browser test in docs/widgets, a few at a time. Each one uses its own
// browser and a throwaway profile. To run some of them, add part of their names:
//   npm run test:browser -- pages sidebar
'use strict';
const {spawn}=require('node:child_process'),fs=require('node:fs'),path=require('node:path'),os=require('node:os');
const root=path.join(__dirname,'..'),folder='docs/widgets',wanted=process.argv.slice(2);
const tests=fs.readdirSync(path.join(root,folder)).filter(f=>/^test-.*\.cjs$/.test(f)&&(!wanted.length||wanted.some(w=>f.includes(w))));
if(!tests.length){console.error('No browser test matches: '+wanted.join(' '));process.exit(1)}
if(!fs.existsSync(path.join(root,'docs/template-packs.html'))){console.error('Run "npm run build:workshop" first.');process.exit(1)}
const limit=Number(process.env.JOBS)||Math.max(1,Math.min(5,Math.floor(os.availableParallelism()/2))),minutes=3;
const queue=tests.slice(),failed=[];
const next=()=>new Promise(done=>{
  const file=queue.shift();if(!file)return done(false);
  const start=Date.now(),child=spawn(process.execPath,[path.join(folder,file)],{cwd:root});let output='';
  const timer=setTimeout(()=>{output+='\nStopped after '+minutes+' minutes.';child.kill()},minutes*60000);
  for(const stream of [child.stdout,child.stderr])stream.on('data',data=>output+=data);
  child.on('close',code=>{
    clearTimeout(timer);const ok=code===0;if(!ok)failed.push(file);
    console.log((ok?'ok    ':'FAILED ')+file+' '+Math.round((Date.now()-start)/1000)+'s'+(ok?'':'\n'+output.trim()));done(true);
  });
});
Promise.all(Array.from({length:limit},async()=>{while(await next());})).then(()=>{
  console.log(tests.length-failed.length+' of '+tests.length+' passed'+(failed.length?'. Failed: '+failed.join(', '):''));
  process.exitCode=failed.length?1:0;
});
