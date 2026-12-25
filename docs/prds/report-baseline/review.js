"use strict";
const TrusReview = (() => {
  const source = CronPreview;
  const storageKey = "trus-review-22";
  const repo = "example/interop";
  const parameters = new URLSearchParams(location.search);
  const el = (id) => document.getElementById(id);
  let loaded;
  try { loaded = JSON.parse(sessionStorage.getItem(storageKey)); } catch {}
  function initialData() {
    const items = [
      {name:"CronSchedule",version:"0.2",phase:"Locked",ready:true},
      {name:"CronJob",version:"0.2",phase:"Locked",ready:true},
      {name:"CronInvokeError",version:"0.2",phase:"Locked",ready:false,blocker:"Waiting for QA review"},
      {name:"CronOutput",version:"0.2",phase:"Proposed",ready:false},
      {name:"CreateWidget",version:"0.2",phase:"Proposed",ready:false},
      {name:"CreateWidget",version:"0.1",phase:"Released",ready:true}
    ];
    return {items,events:[]};
  }
  const data = loaded || initialData();
  const save = () => { try { sessionStorage.setItem(storageKey, JSON.stringify(data)); } catch {} };
  const key = item => item.version + "/" + item.name;
  const specFor = item => source[item.name+"@"+item.version] || source[item.name];
  const info = (item, field) => item[field] ?? specFor(item)?.[field] ?? "—";
  const status = item => item.phase === "Locked" && item.ready ? "Ready to release" : item.phase;
  function statusClass(item) {
    if (item.ready || item.phase === "Released") return "ok";
    return item.phase === "Locked" ? "warn" : "dim";
  }
  const typeUrl = item => "type.html?" + new URLSearchParams({name:item.name,version:item.version});
  const typeFor = (name, ver) => data.items.find(item => item.name === name && item.version === ver)
    || data.items.find(item => item.name === name);

  function make(tag,text,cls) {
    const node = document.createElement(tag);
    if (text) node.textContent = text;
    if (cls) node.className = cls;
    return node;
  }
  function link(text,href) { const node=make("a",text); node.href=href; return node; }
  function button(text,fn) {
    const node=make("button",text); node.type="button"; node.addEventListener("click",fn); return node;
  }
  function disclosure(label,content) {
    const section=make("details"); section.append(make("summary",label),content); return section;
  }
  function pre(text) { return make("pre",text); }
  function table(headers,rows) {
    const table=make("table");
    const heading=table.createTHead().insertRow();
    headers.forEach(label => { const th=make("th",label); th.scope="col"; heading.append(th); });
    const body=table.createTBody();
    rows.forEach(row => { const tr=body.insertRow(); for (const cell of row) tr.insertCell().append(cell); });
    return table;
  }
  function blocker(item) {
    if (item.phase === "Proposed") return "Lock before verification";
    if (item.phase === "Released") return "Already released";
    if (!item.ready) return item.blocker || "Waiting for consumer evidence and QA";
    const pending=(specFor(item)?.uses || []).map(name=>typeFor(name,item.version)).find(dep=>dep?.phase !== "Released");
    return pending ? "Release with " + pending.name : "Ready";
  }
  function canAct(item,verb) {
    if (verb === "Lock") return item.phase === "Proposed";
    if (verb === "Unlock") return item.phase === "Locked";
    if (verb === "Verify") return item.phase === "Locked" && !item.ready;
    return item.phase === "Locked" && item.ready;
  }
  function releaseGroup(selected) {
    const group=selected.filter(item=>canAct(item,"Release"));
    let removed;
    do {
      removed=false;
      for (let index=group.length-1;index>=0;index-=1) {
        const item=group[index];
        const missing=(specFor(item)?.uses || []).map(name=>typeFor(name,item.version))
          .some(dep=>!dep || (dep.phase !== "Released" && !group.includes(dep)));
        if (missing) { group.splice(index,1); removed=true; }
      }
    } while (removed);
    return group;
  }
  function confirmAction(verb, selected, refresh, trigger) {
    const included=verb==="Release" ? releaseGroup(selected) : selected.filter(item=>canAct(item,verb));
    const excluded=selected.filter(item=>!included.includes(item));
    const list=make("dialog"); const heading=make("h2",verb+" selected types"); heading.id="confirm-title";
    list.setAttribute("aria-labelledby",heading.id);
    list.append(heading,make("p",included.length+" included · "+excluded.length+" selected types left out"));
    const names=make("ul",null,"confirm-items");
    included.forEach(item=>names.append(make("li",item.name+" · "+item.version)));
    if (included.length) list.append(names);
    if (excluded.length) {
      list.append(make("h3","Left out"));
      const reasons=make("ul",null,"confirm-items");
      excluded.forEach(item=>reasons.append(make("li",item.name+" · "+(verb==="Release" ? blocker(item) : status(item)))));
      list.append(reasons);
    }
    if (verb === "Release") {
      const others=data.items.filter(item=>selected.some(pick=>pick.version===item.version) && !selected.includes(item));
      if (others.length) {
        const unselected=make("ul",null,"confirm-items");
        others.forEach(item=>unselected.append(make("li",item.name+" · Not selected ("+status(item)+")")));
        list.append(disclosure("Other types left out ("+others.length+")",unselected));
      }
      list.append(make("p","Released types are permanent.","dim"));
    }
    if (verb === "Verify") list.append(make("p","Preview only: simulates passing consumer tests and QA. No code is run.","dim"));
    const menu=make("menu");
    const cancel=button("Cancel",()=>list.close()); cancel.autofocus=true;
    const confirm=button(verb+" "+included.length,()=>{
      for (const item of included) {
        if (verb==="Verify") { item.ready=true; item.blocker=""; continue; }
        item.phase={Lock:"Locked",Unlock:"Proposed",Release:"Released"}[verb];
        if (verb !== "Release") { item.ready=false; item.blocker=""; }
        data.events.push({name:item.name,version:item.version,verb,actor:"rand",time:new Date().toISOString()});
      }
      save();
      list.close();
      refresh();
    });
    confirm.disabled=!included.length;
    menu.append(cancel,confirm); list.append(menu);
    list.addEventListener("close",()=>{ list.remove(); if (trigger?.isConnected) trigger.focus(); });
    document.body.append(list); list.showModal();
  }
  function actions(container,selected,refresh,clear) {
    container.replaceChildren();
    const row=make("div",null,"selection");
    row.append(make("span",selected.length+" selected","dim"));
    for (const verb of ["Lock","Unlock","Release","Verify"]) {
      const control=button(verb==="Verify"?"Simulate QA":verb,()=>confirmAction(verb,selected,refresh,control));
      control.disabled=!selected.some(item=>canAct(item,verb));
      row.append(control);
    }
    if (clear) {
      const reset=button("Clear selection",clear); reset.disabled=!selected.length; row.append(reset);
    }
    container.append(row);
  }
  function diff(before,after) {
    const left=before ? before.split("\n") : [];
    const right=after ? after.split("\n") : [];
    const lengths=Array.from({length:left.length+1},()=>Array(right.length+1).fill(0));
    for (let i=left.length-1;i>=0;i-=1) {
      for (let j=right.length-1;j>=0;j-=1) {
        lengths[i][j]=left[i]===right[j] ? 1+lengths[i+1][j+1] : Math.max(lengths[i+1][j],lengths[i][j+1]);
      }
    }
    const out=pre("");
    let i=0,j=0;
    while (i<left.length || j<right.length) {
      if (i<left.length && j<right.length && left[i]===right[j]) out.append(make("span","  "+left[i++]+"\n")),j+=1;
      else if (i<left.length && (j===right.length || lengths[i+1][j]>=lengths[i][j+1])) out.append(make("span","− "+left[i++]+"\n","bad"));
      else out.append(make("span","+ "+right[j++]+"\n","ok"));
    }
    return out;
  }
  const json = value => value ? JSON.stringify(value,null,2) : "";
  function details(item) {
    const root=make("div",null,"inline-diff");
    const spec=specFor(item);
    root.append(make("p","Release status: "+blocker(item)));
    if (spec) {
      const schemaDiff=disclosure("JSON Schema diff",diff(json(spec.schemaBefore),json(spec.schema)));
      schemaDiff.open=true;
      root.append(schemaDiff,disclosure("Pydantic source diff",diff(spec.modelBefore,spec.model)),
        disclosure("Rust rendering diff",diff(spec.rustBefore || "",spec.rust)));
      if (spec.typescript) root.append(disclosure("TypeScript rendering diff",diff(spec.typescriptBefore || "",spec.typescript)));
    } else {
      const before=info(item,"before")==="—" ? "" : "value: "+info(item,"before");
      root.append(disclosure("Stored definition diff",diff(before,"value: "+info(item,"after"))));
    }
    root.append(link("Open type reference",typeUrl(item)));
    return root;
  }
  function listPage(summary) {
    const selected=new Set();
    const expanded=new Set();
    const filter=el("state");
    const version=el("version");
    const query=el("query");
    const kind=el("kind");
    const sort=el("sort");
    if (parameters.get("version") && [...version.options].some(option=>option.value===parameters.get("version"))) {
      version.value=parameters.get("version");
    }
    if (parameters.get("state") && [...filter.options].some(option=>option.value===parameters.get("state"))) {
      filter.value=parameters.get("state");
    } else if (!summary && version.value==="0.1") filter.value="Released";
    function visible() {
      const term=query.value.trim().toLowerCase();
      const matching=data.items.filter(item=>(!version.value || item.version===version.value) &&
        (!kind?.value || info(item,"kind")===kind.value) &&
        (!filter.value || (filter.value==="Needs attention" ? item.phase!=="Released" : status(item)===filter.value)) &&
        item.name.toLowerCase().includes(term)).sort((a,b)=>sort?.value==="status" ?
          status(a).localeCompare(status(b)) || a.name.localeCompare(b.name) : a.name.localeCompare(b.name));
      if (!summary || version.value) return matching;
      return matching.filter(item=>!matching.some(other=>other.name===item.name && other.version>item.version));
    }
    function updateSelection() {
      const rows=visible();
      el("select-page").checked=rows.length>0 && rows.every(item=>selected.has(key(item)));
      el("select-page").indeterminate=rows.some(item=>selected.has(key(item))) && !el("select-page").checked;
      actions(el("actions"),data.items.filter(item=>selected.has(key(item))),()=>{
        selected.clear(); render(); el("select-page").focus();
      },()=>{selected.clear();render();el("select-page").focus();});
    }
    function render() {
      if (!summary) {
        el("version-name").textContent=version.value;
        const same=data.items.filter(item=>item.version===version.value);
        for (const [id,state] of [["proposed","Proposed"],["locked","Locked"],["ready","Ready to release"],["released","Released"]]) {
          el(id+"-count").textContent=same.filter(item=>status(item)===state).length;
        }
        for (const tile of document.querySelectorAll("[data-filter]")) tile.setAttribute("aria-pressed",String(filter.value===tile.dataset.filter));
        const count=data.items.filter(item=>item.version==="0.2" && item.phase==="Released").length;
        el("released-02").hidden=!count;
        el("released-version-count").textContent=count;
      }
      const items=visible();
      el("rows").replaceChildren();
      for (const item of items) {
        const row=el("rows").insertRow();
        row.className="change-row";
        const check=make("input"); check.type="checkbox"; check.checked=selected.has(key(item));
        check.setAttribute("aria-label","Select "+item.name);
        check.addEventListener("change",()=>{ if(check.checked)selected.add(key(item));else selected.delete(key(item));updateSelection(); });
        row.insertCell().append(check);
        const name=row.insertCell();
        if (summary) {
          name.append(link(item.name,typeUrl(item)));
          const latest=data.items.filter(other=>other.name===item.name && other.phase==="Released").map(other=>other.version).sort().at(-1);
          row.insertCell().textContent=info(item,"kind");
          row.insertCell().append(make("span",status(item),"pill "+statusClass(item)));
          for (const text of [latest||"—",item.phase==="Released"?"—":item.version,item.ready?"Python, Rust · demo":"—",info(item,"change")]) row.insertCell().textContent=text;
        } else {
          const open=button(item.name,()=>{
            const show=detail.hidden;
            detail.hidden=!show;open.setAttribute("aria-expanded",String(show));
            if(show)expanded.add(key(item));else expanded.delete(key(item));
          });
          open.className="row-expand m";
          open.setAttribute("aria-expanded",String(expanded.has(key(item))));
          name.append(open,make("div",status(item),"row-status pill "+statusClass(item)));
          const changes=row.insertCell();
          changes.append(info(item,"change"));
          if (item.phase!=="Released") changes.append(make("span",blocker(item),"change-kind dim"));
          row.insertCell().append(make("span",info(item,"before"),"m"));
          row.insertCell().append(make("span",info(item,"after"),"m"));
          const detail=el("rows").insertRow();detail.className="row-detail";detail.hidden=!expanded.has(key(item));
          const cell=detail.insertCell();cell.colSpan=5;cell.append(details(item));
          cell.querySelector("a").href=typeUrl(item)+"&"+new URLSearchParams({from:"home",list:items.map(key).join(",")});
        }
      }
      el("range").textContent=items.length ? items.length+" shown" : "No matching types";
      updateSelection();
    }
    const reset=()=>{selected.clear();render();};
    for (const control of [filter,version,query,kind,sort].filter(Boolean)) control.addEventListener(control===query?"input":"change",reset);
    for (const tile of document.querySelectorAll("[data-filter]")) tile.addEventListener("click",()=>{
      filter.value=filter.value===tile.dataset.filter?"Needs attention":tile.dataset.filter;reset();
    });
    el("select-page").addEventListener("change",event=>{
      for(const item of visible()) if(event.target.checked)selected.add(key(item));else selected.delete(key(item));
      render();el("select-page").focus();
    });
    render();
  }

  function card(title,...children) {
    const node=make("section",null,"card");node.append(make("h3",title),...children);return node;
  }
  function tabs(spec) {
    const values=[["Pydantic",spec.model],["Rust",spec.rust],["TypeScript",spec.typescript],["C",spec.c]];
    const box=make("div");
    const tablist=make("div",null,"controls");tablist.setAttribute("role","tablist");tablist.setAttribute("aria-label","Language renderings");
    const panel=make("div");panel.id="language-panel";panel.setAttribute("role","tabpanel");panel.tabIndex=0;
    const buttons=values.map(([name],index)=>{
      const tab=button(name,()=>activate(index,false));tab.id="language-"+index;tab.setAttribute("role","tab");tab.setAttribute("aria-controls",panel.id);
      tab.addEventListener("keydown",event=>{
        const targets={ArrowLeft:(index+values.length-1)%values.length,ArrowRight:(index+1)%values.length,Home:0,End:values.length-1};
        if(event.key in targets){event.preventDefault();activate(targets[event.key],true);}
      });return tab;
    });
    function activate(index,focus) {
      buttons.forEach((tab,position)=>{tab.setAttribute("aria-selected",String(position===index));tab.tabIndex=position===index?0:-1;});
      panel.setAttribute("aria-labelledby",buttons[index].id);
      const [name,text]=values[index];
      const note=!text?(name==="TypeScript"?"Not supplied in the repository’s generated TypeScript":"Not supplied"):
        name==="Pydantic" || spec.previewProposal?"Preview rendering · Not tested":"From integrate/phase-a (9d89a69)";
      panel.replaceChildren(make("p",note,"note"));
      if(text)panel.append(pre(text));
      if(focus)buttons[index].focus();
    }
    tablist.append(...buttons);box.append(tablist,panel);activate(0,false);return box;
  }
  function reference() {
    const item=typeFor(parameters.get("name") || "CronSchedule",parameters.get("version") || "0.2");
    const main=el("reference");
    if(!item){main.append(make("p","Type not found."));return;}
    const spec=specFor(item);
    const from=parameters.get("from");
    const context=(parameters.get("list")||"").split(",");
    const index=context.indexOf(key(item));
    function render() {
      const navigation=make("div",null,"crumb");
      navigation.append(link("trus · example","home.html")," · ",link("Types","types.html"));
      [["Previous type",index-1],["Next type",index+1]].forEach(([label,position])=>{
        const other=index>=0 && data.items.find(candidate=>key(candidate)===context[position]);
        if(other)navigation.append(" · ",link(label,typeUrl(other)+"&"+new URLSearchParams({from,list:context.join(",")})));
      });
      const heading=make("div",null,"head");
      heading.append(make("h1",item.name,"name"),make("span",info(item,"kind"),"pill"),make("span",status(item),"pill "+statusClass(item)),make("span",item.version,"pill"));
      const toolbar=make("div");
      const digest=disclosure("Preview digest "+spec.digest.slice(0,4)+"…"+spec.digest.slice(-4),pre(spec.digest));
      digest.className="sub summary-detail";
      main.replaceChildren(navigation,heading,digest,toolbar);
      actions(toolbar,[item],()=>{render();main.querySelector("h1").tabIndex=-1;main.querySelector("h1").focus();});
      if(item.phase!=="Released") main.append(card("Changes since the last release",
        make("p",info(item,"before")+" → "+info(item,"after")),details(item)));
      main.append(card("Members",table(["Member","Type","Contract"],spec.members)));
      const summary=spec.schema.type==="object" ? Object.keys(spec.schema.properties).join(", ") :
        spec.schema.type==="array"?"Array of emitted JSON values":"String";
      main.append(card("JSON Schema",make("p",summary),make("p",spec.schemaSource,"note"),
        disclosure("Full JSON Schema",pre(json(spec.schemaRefs ? {...spec.schema,$defs:spec.schemaRefs} : spec.schema)))));
      main.append(card("Language renderings",tabs(spec)));
      const examples=spec.examples.map(([input,output,origin])=>[pre(input),output===null?make("span","Request only"):pre(output),origin]);
      main.append(card("Examples from repository tests",table(["Input","Written as","Source"],examples)));
      const evidence=make("p",item.ready?"Passing reports in this workflow are simulated.":"No passing preview report is recorded for this type.");
      main.append(card("Test evidence",evidence,link("View "+repo+" evidence by language","evidence-report.html?"+new URLSearchParams({name:item.name,version:item.version}))));
      for(const [label,refs] of [["Uses",spec.uses],["Used by",spec.usedBy]]) {
        const list=make("div",null,"checks");
        for(const name of refs){const target=typeFor(name,item.version);if(target)list.append(link(name,typeUrl(target)));}
        if(!list.childNodes.length)list.append("None");
        main.append(card(label,list));
      }
      const history=data.events.filter(event=>event.name===item.name).map(event=>[event.version,event.verb,event.actor,event.time]);
      if(item.version==="0.1") history.unshift(["0.1","Released","rand","Example history"]);
      main.append(card("History",history.length?table(["Version","Action","By","Time"],history):make("p","No preview actions recorded.")));
    }
    render();
  }

  function evidence() {
    const item=typeFor(parameters.get("name")||"CronSchedule",parameters.get("version")||"0.2");
    const main=el("evidence");
    if(!item) return;
    const spec=specFor(item);
    const crumb=make("div",null,"crumb");
    crumb.append(link("trus · example","home.html")," · ",link(item.name+" "+item.version,typeUrl(item)));
    const heading=make("div",null,"head");heading.append(make("h1",repo,"name"));
    main.append(crumb,heading,make("p","Test evidence for "+item.name+" "+item.version+" · Preview outcomes","sub"),
      disclosure("Preview digest "+spec.digest.slice(0,4)+"…"+spec.digest.slice(-4),pre(spec.digest)));
    const command={CronSchedule:"cargo test cron_mirror_matches_live_json",CronJob:"cargo test cron_timeout_uses_standard_duration_serialization",
      CronInvokeError:"cargo test cron_mirror_matches_live_json",CronOutput:"cargo test cron_mirror_matches_live_json",CreateWidget:"cargo test --test widget"};
    for(const language of ["Python","Rust"]){
      const text=language==="Rust"?"Repository command: "+command[item.name]:"No Python suite supplied in this repository revision.";
      const result=item.ready?"Pass (simulated)":"Missing";
      main.append(card(language,table(["Case","Result","Evidence"],[["contract-wire",result,disclosure("Report details",make("p",text))]])));
    }
    main.append(card("QA review",make("p",item.ready?"Passing QA in the preview is simulated.":"Waiting for a passing QA review."),link("Back to type",typeUrl(item))));
  }
  return {home:()=>listPage(false),summary:()=>listPage(true),reference,evidence};
})();
