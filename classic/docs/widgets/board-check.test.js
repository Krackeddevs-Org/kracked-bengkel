// Rules for the Infinity Board. Run with: node --test docs/widgets/board-check.test.js
const test=require('node:test'),assert=require('node:assert/strict');
const {readFileSync}=require('node:fs'),{resolve}=require('node:path');
const boardCheck=Function(readFileSync(resolve(__dirname,'board-check.js'),'utf8')+'\nreturn boardCheck')();
const item=(id,x=0,y=0,more={})=>({id,x,y,w:300,h:200,...more});
const ok=(before,after=before)=>boardCheck.arrange(before,after);
const refuses=(before,after,message)=>assert.throws(()=>boardCheck.arrange(before,after),message);

test('returns the checked geometry in the order it was given',()=>{
  assert.deepEqual(ok([]),[]);
  const before=[item(1),item(2,400)],after=[item(2,0,300,{locked:false,title:'kept out'}),item(1)];
  assert.deepEqual(ok(before,after),[item(2,0,300),item(1)]);
});
test('leaves the items it was given alone',()=>{
  const before=[Object.freeze(item(1)),Object.freeze(item(2,400))];
  assert.notEqual(ok(before)[0],before[0]);
});
test('accepts edges that touch and refuses any shared area',()=>{
  ok([item(1),item(2,300),item(3,0,200),item(4,300,200)]);
  for(const other of [item(2),item(2,299),item(2,-299),item(2,0,199),item(2,0,-199),item(2,299,199),
    item(2,-100,-100,{w:600,h:500})])refuses([item(1),item(2,5000)],[item(1),other],/overlap/);
});
test('refuses items that already overlap',()=>refuses([item(1),item(2,10)],[item(1),item(2,10)],/overlap/));
test('keeps position and size inside the limits',()=>{
  for(const [key,low,high] of [['x',-1000000,1000000],['y',-1000000,1000000],['w',300,1800],['h',200,1800],['id',1,2147483647]]){
    for(const value of [low,high])ok([{...item(1),[key]:value}]);
    for(const value of [low-1,high+1,low+.5,NaN,Infinity,String(low),null,undefined])
      refuses([{...item(1),[key]:value}],[{...item(1),[key]:value}],/Invalid board item\. /);
  }
  for(const value of [null,undefined,1,'item',[]])refuses([value],[value],/Invalid board item\. /);
});
test('needs the same items before and after',()=>{
  refuses([item(1)],[],/same items/);refuses([item(1)],null,/same items/);refuses(undefined,[],/same items/);
  refuses([item(1)],[item(2)],/exactly the current/);
  refuses([item(1),item(2,400)],[item(1),item(1,400)],/Duplicate/);
  refuses([item(1),item(1,400)],[item(1),item(2,400)],/Duplicate/);
});
test('holds locked items where they are',()=>{
  const before=[item(1,0,0,{locked:true}),item(2,400)];
  ok(before,[item(1),item(2,800)]);
  for(const change of [{x:-8},{y:8},{w:308},{h:208}])refuses(before,[{...item(1),...change},item(2,800)],/locked/);
  refuses([item(1,0,0,{locked:'yes'})],[item(1)],/lock/);
});
test('takes up to 160 items',()=>{
  const board=n=>Array.from({length:n},(_,i)=>item(i+1,(i%16)*300,Math.floor(i/16)*200));
  assert.equal(ok(board(160)).length,160);refuses(board(161),board(161),/up to 160/);
});
