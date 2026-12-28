// Where each widget sits on a page, which ones were placed by hand, and the
// history that older backups carry. Saving and Edit layout both use this.
const pageLayout=(()=>{
  // Older backups can name these sources in their layout history.
  const names={paste:'Copy & paste',claude:'Claude Code',codex:'Codex',manual:'Arrange myself'};
  const same=(a,b)=>a&&b&&a.row===b.row&&a.col===b.col&&a.span===b.span;
  const byPosition=(a,b)=>a.row-b.row||a.col-b.col;
  const sort=items=>items.slice().sort(byPosition);
  const at=(items,id)=>items.find(w=>w.id===id);
  const exact=(x,keys)=>x&&typeof x==='object'&&!Array.isArray(x)&&
    Object.keys(x).length===keys.length&&keys.every(k=>Object.hasOwn(x,k));
  const positive=n=>Number.isInteger(n)&&n>0&&n<=2147483648;
  const pick=id=>id?p.pages[id]:p;
  const safeToken=id=>typeof id==='string'&&/^[a-f0-9]{32}$/.test(id);
  const keyForId=(meta,id)=>Object.keys(meta.ids).find(k=>meta.ids[k]===id);
  // A placement ID is local to a page. Preserve it across reorders, including
  // for multiple lists of the same kind. Retire the ID when its widget leaves.
  function metaFor(desk,prior,manual=[]){
    const keys=desk.panels.flat(), ids={};
    let next=positive(prior?.next)?prior.next:1;
    for(const key of keys){
      const id=prior?.ids?.[key];
      if(positive(id)&&id<next&&!Object.values(ids).includes(id))ids[key]=id;
    }
    for(const key of keys)if(!ids[key])ids[key]=next++;
    const keep=list=>keys.filter(k=>Array.isArray(list)&&list.includes(k));
    const rev=Number.isSafeInteger(prior?.rev)&&prior.rev>=0?prior.rev:0;
    const history=(Array.isArray(prior?.history)?prior.history:[]).slice(-8).filter(r=>
      safeToken(r?.request)&&Object.hasOwn(names,r.source)&&Array.isArray(r.changes)&&
      r.changes.length>0&&r.changes.length<=24&&r.changes.every(c=>
        exact(c?.before,['id','row','col','span'])&&exact(c?.after,['id','row','col','span'])&&
        positive(c.before.id)&&c.before.id===c.after.id));
    return {ids,next,rev,locks:keep(prior?.locks),manual:keep(prior?.manual??manual),history};
  }
  function restore(data){
    p.design={};
    for(const id of ['',...Object.keys(p.pages)]){
      const desk=pick(id),prior=data?.[id];
      // Unknown placements in an older backup are user-owned until released.
      const stock=!id&&(
        JSON.stringify(defaultPanels())===JSON.stringify(desk.panels)&&
        JSON.stringify(defaultLayout())===JSON.stringify(desk.layout)||
        p.starter==='blank'&&desk.layout.type==='left'&&!desk.layout.top&&
        JSON.stringify(desk.panels)==='[["next"],["week"],[]]');
      if(prior||!stock&&desk.panels.flat().length){
        p.design[id]=metaFor(desk,prior,stock?[]:desk.panels.flat());
      }
    }
  }
  function saved(){
    const entries=['',...Object.keys(p.pages)].filter(id=>p.design?.[id]||pick(id).panels.some(col=>col.length));
    return entries.length?Object.fromEntries(entries.map(id=>[id,metaFor(pick(id),p.design?.[id])])):undefined;
  }
  function remember(desk=pageDesk(),id=pageKey()){
    p.design??={};
    return p.design[id]=metaFor(desk,p.design[id]);
  }

  // Convert the actual portable lanes into six logical tracks. The old column
  // presets read down a lane on phones, so keep that order for the Before view.
  function geometry({panels,layout:l},m){
    const out=[], [left,right,wide]=panels;
    function add(k,row,col,span){out.push({id:m.ids[k],row,col,span,locked:m.locks.includes(k)});}
    if(l.type!=='grid'){
      const base=l.top?wide.length:0, split=l.type==='even'?3:l.type==='left'?4:2;
      const both=left.length&&right.length;
      left.forEach((k,i)=>add(k,base+i,0,both?split:6));
      right.forEach((k,i)=>add(k,base+i,both?split:0,both?6-split:6));
      wide.forEach((k,i)=>add(k,(l.top?0:Math.max(left.length,right.length))+i,0,6));
    }else{
      const cells=gridCells(l,panels);
      const lanes=l.byRow?Array.from({length:Math.max(left.length,right.length)},(_,i)=>[left[i],right[i]]).flat().filter(Boolean):left.concat(right);
      let row=0,col=0;
      for(const k of l.top?wide.concat(lanes):lanes.concat(wide)){
        const span=tileSpan(l,k,wide.includes(k)?2:0);
        if(col+span>6){row++;col=0;}
        add(k,cells?.[k]?.row??row,cells?.[k]?.col??col,span);
        col+=span;
      }
    }
    return sort(out);
  }
  function manual(before,after){
    const old=remember(before), m=metaFor(after,old);
    const original=geometry(before,old), current=geometry(after,m);
    const changed=current.filter(w=>!same(w,at(original,w.id))).map(w=>w.id);
    if(changed.length||current.length!==original.length){
      m.rev++;
      m.manual=[...new Set(m.manual.concat(changed.map(id=>keyForId(m,id))))];
      for(const receipt of m.history){
        if(receipt.changes.some(c=>changed.includes(c.after.id)))receipt.conflict=true;
      }
    }
    p.design[pageKey()]=m;
  }
  function seed(desk,prior){
    const m=metaFor(desk,prior);
    return geometry(desk,m).map(t=>({...t,key:keyForId(m,t.id)}));
  }
  return {restore,manual,saved,seed};
})();
