// Checks the Infinity Board before anything moves or saves. Written for Kracked
// Kracked Bengkel in plain JavaScript, so the board needs no compiled engine.
// It returns the exact geometry it checked, in the order it was asked for.
const boardCheck=(()=>{
  const most=160, reach=1000000, last=2147483647;
  const errors={
    count:'Include the same items before and after, up to 160 per board.',
    item:'Invalid board item. Check the ID, position and size (300–1800 wide, 200–1800 high).',
    lock:'Invalid board item lock.',
    twice:'Duplicate board item ID. Include each item only once.',
    set:'The arrangement must include exactly the current board items.',
    held:'A locked item cannot be moved or resized.',
    overlap:'Two board items overlap. Leave enough room for both.'
  };
  const fail=key=>{throw new Error(errors[key])};
  const within=(n,min,max)=>Number.isInteger(n)&&n>=min&&n<=max;
  function read(item){
    if(!item||typeof item!=='object'||Array.isArray(item))fail('item');
    const {id,x,y,w,h,locked=false}=item;
    if(!within(id,1,last)||!within(x,-reach,reach)||!within(y,-reach,reach)||
      !within(w,300,1800)||!within(h,200,1800))fail('item');
    if(typeof locked!=='boolean')fail('lock');
    return {id,x,y,w,h,locked};
  }
  function index(items){
    const found=new Map();
    for(const item of items){
      if(found.has(item.id))fail('twice');
      found.set(item.id,item);
    }
    return found;
  }
  // Touching edges are fine. Only a shared area counts as an overlap.
  const overlaps=(a,b)=>a.x<b.x+b.w&&b.x<a.x+a.w&&a.y<b.y+b.h&&b.y<a.y+a.h;
  function arrange(before,after){
    if(!Array.isArray(before)||!Array.isArray(after)||before.length!==after.length||before.length>most)fail('count');
    const now=before.map(read),next=after.map(read),current=index(now);
    index(next);
    // At most 160 items, so comparing each pair is quick enough.
    next.forEach((item,i)=>{
      const old=current.get(item.id);
      if(!old)fail('set');
      if(old.locked&&(old.x!==item.x||old.y!==item.y||old.w!==item.w||old.h!==item.h))fail('held');
      for(let j=0;j<i;j++)if(overlaps(next[j],item))fail('overlap');
    });
    return next.map(({id,x,y,w,h})=>({id,x,y,w,h}));
  }
  return Object.freeze({arrange});
})();
