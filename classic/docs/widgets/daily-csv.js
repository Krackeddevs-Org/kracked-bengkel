// Daily CSV adapter. Only the summary leaves this function. Never return raw
// records, free-text coverage notes, ignored fields or values in error messages.
const dailyCsv=(()=>{
  const number=new Intl.NumberFormat('en-US',{maximumFractionDigits:2});
  const count=val=>number.format(val);
  const fail=message=>{throw Error(message)};

  function table(text){
    if(typeof text!=='string')fail('Choose a daily CSV.');
    if(text.length>1048576||new TextEncoder().encode(text).length>1048576)
      fail('Use a daily CSV up to 1 MiB.');
    if(!text.trim())fail('Choose a non-empty daily CSV.');
    text=text.replace(/^\uFEFF/,'').replace(/\r\n?/g,'\n')+'\n';
    // Match at the current offset only. A comma or newline ends a field
    // unless inside quotes. Double quotes inside quoted fields are escaped.
    const cell=/(?:"((?:[^"]|"")*)"|([^",\n]*))(,|\n)/y;
    let names,row=[];
    const rows=[];
    while(cell.lastIndex<text.length){
      const match=cell.exec(text);
      if(!match)fail('Check the CSV quotes and commas.');
      const value=(match[2]??match[1].replace(/""/g,'"')).trim();
      if(value.length>4096||row.length>=128)fail('Use up to 128 columns and 4,096 characters per field.');
      row.push(value);
      if(match[3]===',')continue;
      if(row.length===1&&!value){row=[];continue}
      if(!names){
        names=row.map(n=>n.toLowerCase().replace(/[ -]+/g,'_'));
        if(names.some(n=>!n)||new Set(names).size!==names.length)
          fail('Give each column a unique, non-empty heading.');
      }else{
        if(row.length!==names.length)fail('Check the number of columns on each CSV row.');
        if(rows.length>=3660)fail('Use up to 3,660 daily rows.');
        rows.push(row);
      }
      row=[];
    }
    if(!rows.length)fail('Include a header and at least one day of data.');
    return {names,rows};
  }

  // A schema declares counts and matched-day fractions. No per-day rates
  // are averaged. Keep the main property apart from other site breakdowns.
  const fields=[
    ['cf_visits','Visits'],['cf_views','Page views'],
    ['cf_mobile_views','Mobile share','cf_views','views'],
    ['ph_map_loads_with_profile','Map loads with a profile','ph_map_loads','map loads'],
    ['ph_map_loads_with_tab','Map loads with a tab','ph_map_loads','map loads'],
    ['ph_zero_match_searches','Searches without matches','ph_map_searches','map searches'],
    ['ph_checklist_opens','Checklist opens'],['ph_final_ticks','Final ticks']
  ];
  // Arbitrary exports often include IDs, balances and daily unique counts.
  // Only sum known additive values or fields explicitly marked as additive.
  const counts=new Set(('visits views pageviews page_views sessions impressions clicks signups sign_ups leads '+
    'conversions downloads orders purchases bookings cancellations returns shipments tickets requests '+
    'errors events searches lessons tasks_completed sales units units_sold').split(' '));
  const amounts=new Set(['revenue','spend','cost','expenses']);
  function generic(name){
    if(!/^[a-z][a-z0-9_]{0,35}$/.test(name))return;
    const decimal=amounts.has(name)||name.startsWith('sum_');
    if(!decimal&&!counts.has(name)&&!name.endsWith('_count'))return;
    const label=name.replace(/^sum_/,'').replace(/_/g,' ').trim();
    if(label)return [name,label[0].toUpperCase()+label.slice(1),null,null,decimal];
  }
  function numeric(raw,decimal){
    if(!raw)return null;
    if(!(decimal?/^-?\d+(?:\.\d{1,2})?$/:/^\d+$/).test(raw))
      fail('Use whole, non-negative counts or blank cells. Amounts allow two decimal places.');
    // Add amounts in minor units so totals do not accumulate rounding error.
    const [whole,fraction='']=raw.split('.');
    const value=decimal?Number(whole+fraction.padEnd(2,'0')):Number(raw);
    if(!Number.isSafeInteger(value))fail('A metric exceeds the supported number range.');
    return value;
  }
  function read(text){
    const {names,rows}=table(text);
    const dates=names.filter(k=>['date','day','date_myt'].includes(k));
    if(dates.length!==1)fail('Include one date, day or date_MYT column using YYYY-MM-DD.');
    const date=names.indexOf(dates[0]),flag=names.indexOf('coverage');
    const days=new Set();
    for(const r of rows){
      const d=r[date],time=Date.parse(d+'T00:00:00Z');
      if(!/^\d{4}-\d{2}-\d{2}$/.test(d)||!Number.isFinite(time)||new Date(time).toISOString().slice(0,10)!==d)
        fail('Use a valid YYYY-MM-DD date on each row.');
      if(days.has(d))fail('Use a single row per date so daily totals are counted once.');
      days.add(d);
    }
    rows.sort((a,b)=>a[date].localeCompare(b[date]));
    const start=rows[0][date],last=rows.at(-1),end=last[date];
    const length=1+(Date.parse(end)-Date.parse(start))/86400000;
    const period=(start===end?start:start+' – '+end)+(dates[0]==='date_myt'?' MYT':'');
    const coverage=[days.size+' of '+length+' dates'];
    if(flag>=0){
      const partial=rows.filter(r=>!/^full( day)?$/i.test(r[flag])).length;
      if(partial)coverage.push(partial+' partial or unconfirmed');
      const cutoff=/^Through ([01]\d:[0-5]\d|2[0-3]:[0-5]\d)\b/i.exec(last[flag]);
      if(cutoff)coverage.push('last day through '+cutoff[1]);
    }

    const metrics=[],observations=[];
    const known=fields.filter(([key,_,base])=>names.includes(key)&&(!base||names.includes(base)));
    const spec=known.concat(names.map(generic).filter(Boolean));
    for(const [key,label,base,unit,decimal] of spec){
      const i=names.indexOf(key),j=names.indexOf(base);
      let sum=0,total=0,n=0,firstDay,lastDay;
      for(const row of rows){
        const value=numeric(row[i],decimal),den=base?numeric(row[j]):0;
        if(value===null||den===null)continue;
        if(base&&value>den)fail('A daily subset exceeds its total. Check the source report.');
        sum+=value;total+=den;
        if(!Number.isSafeInteger(sum)||!Number.isSafeInteger(total))
          fail('The total exceeds the supported number range.');
        n++;firstDay??=row[date];lastDay=row[date];
      }
      if(!n)continue;
      const detail=base?[count(sum)+' of '+count(total)+' '+unit]:[];
      const duration=n+(n===1?' day':' days');
      if(n<length)detail.push(duration+' reported',firstDay===lastDay?firstDay:firstDay+' – '+lastDay);
      else if(!base)detail.push('Total across '+duration);
      const value=base?(total?(100*sum/total).toFixed(1)+'%':'No activity'):count(decimal?sum/100:sum);
      if(metrics.some(m=>m.label===label))fail('Use a different name for each daily measure.');
      metrics.push({label,value,detail:detail.join(' · ')});
      if(metrics.length===8)break;
    }
    if(!metrics.length)fail('Add daily counts such as visits or orders, or name an additive column sum_amount.');
    if(names.includes('ph_final_ticks')||names.includes('ph_checklist_opens'))
      observations.push('Checklist opens and final ticks are event counts. They cannot establish a completion rate or a completed transaction.');
    if(spec.length>8)observations.push('Showing up to eight additive measures.');
    return {period,coverage:coverage.join(' · '),metrics,observations};
  }
  return {read};
})();
