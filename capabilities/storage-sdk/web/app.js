YuOsApp.ready.then((app) => {
  "use strict";
  const { localized } = YuOsApp;
  const ui = YuOsUi; ui.showApp(app);
  const notice = document.querySelector("#notice");
  const state = document.querySelector("#result-state");
  const target = document.querySelector("#result");
  function output(value) {
    if (Array.isArray(value.columns) && Array.isArray(value.rows)) {
      state.textContent = localized("{count} rows shown{value}. Database: {database}", { count: value.count, value: value.truncated ? localized(" of {total_rows}; the App bounded the result", { total_rows: value.total_rows }) : "", database: value.database });
      ui.table(target, value.rows, value.columns.map((name, index) => ({ label: name, value: (row) => row[index] })));
    } else if (value.schema !== undefined) {
      document.querySelector("#schema").textContent = value.schema;
      state.textContent = localized("Schema for {database}.{table}", { database: value.database, table: value.table });
    } else if (value.rows_affected !== undefined) {
      state.textContent = localized("Statement committed in {database}; {value}.", { database: value.database, value: value.rows_affected < 0 ?
        localized("row count unavailable for this statement") : localized("{rows_affected} rows affected", { rows_affected: value.rows_affected }) });
      ui.replace(target, [ui.node("pre", value.statement)]);
    } else if (value.data) {
      state.textContent = localized("{count} entries reported by App.", { count: value.count });
      ui.table(target, Object.entries(value.data), [
        { label: localized("Key"), value: (item) => item[0] }, { label: localized("Value"), value: (item) => item[1] },
      ]);
    } else ui.replace(target, [ui.node("pre", typeof value === "string" ? value : JSON.stringify(value, null, 2))]);
  }
  document.querySelector("#kv").hidden = app.id !== "kv";
  document.querySelector("#db").hidden = app.id !== "db";
  document.querySelector("#database-browser").hidden = app.id !== "db";
  if (app.id === "kv") {
    const key = document.querySelector("#key");
    const value = document.querySelector("#value");
    const showKeys = (result) => {
      const keys = Array.isArray(result) ? result : result.keys;
      state.textContent = localized("{keys} matching keys. Values are read only when selected.", { keys: keys.length });
      ui.replace(document.querySelector("#entries"), keys.map((name) => {
        const button = ui.node("button", name);
        button.onclick = () => { key.value = name; document.querySelector("#get").click(); };
        return button;
      }));
    };
    for (const item of [{ button: "get", command: "get" },
      { button: "set", command: "set" }, { button: "list", command: "list" }]) {
      const button = document.querySelector(`#${item.button}`);
      button.onclick = () => void ui.run(button, () => {
        const args = item.command === "list" ? { pattern: document.querySelector("#pattern").value } : { key: key.value };
        if (item.command === "set") args.value = value.value;
        return YuOsApp.call(item.command, args);
      }, (result) => {
        if (item.command === "list") { showKeys(result); return; }
        if (item.command === "get") {
          value.value = result;
          state.textContent = result === "" ? localized("Get returned an empty value for \"{value}\".", { value: key.value }) : localized("Get returned for \"{value}\".", { value: key.value });
          ui.replace(target, [result === "" ? ui.node("p", localized("The key is missing or stores an empty string; this store's get does not distinguish them."), { class: "muted" }) : ui.node("pre", result)]);
        } else {
          state.textContent = localized("Set reported for \"{key}\".", { key: result.key || key.value });
          ui.replace(target, [ui.node("pre", result.value === undefined ? value.value : result.value)]);
        }
      }, notice);
    }
    document.querySelector("#delete").onclick = () => ui.command(app, "del", { key: key.value }, (result) => {
      state.textContent = result.deleted ? localized("Deleted \"{key}\".", { key: result.key }) : localized("No stored entry was deleted for \"{key}\".", { key: result.key });
      target.replaceChildren();
    }, { title: localized("Delete key?"), submitLabel: localized("Delete key"),
      description: localized("Remove only this exact key. No recovery is promised."), fields: { key: { label: localized("Key"), readOnly: true } } });
  } else {
    const database = document.querySelector("#database");
    const sql = document.querySelector("#sql");
    let generation = 0;
    database.oninput = () => { ++generation; document.querySelector("#tables").replaceChildren(); document.querySelector("#schema").textContent = ""; };
    document.querySelector("#query").onclick = (event) => {
      const request = generation;
      void ui.run(event.target, () => YuOsApp.call("query", { database: database.value, sql: sql.value }),
        (value) => { if (request === generation) output(value); }, notice);
    };
    document.querySelector("#execute").onclick = () => ui.command(app, "exec", {
      database: database.value, sql: sql.value,
    }, output, { title: localized("Execute one write statement?"), submitLabel: localized("Execute and commit"),
      description: localized("Review this exact statement and database. Writes are committed by the App; this is not a read-only query."),
      fields: { database: { label: localized("Database"), readOnly: true }, sql: { label: localized("Statement"), type: "textarea", rows: 8 } } });
    for (const [command, label] of [["databases", localized("List databases")], ["tables", localized("Load tables")]]) {
      const button = ui.node("button", label);
      button.onclick = () => {
        const request = generation;
        void ui.run(button, () => YuOsApp.call(command, command === "tables" ? { database: database.value } : {}), (result) => {
          if (request !== generation) return;
          if (command === "databases") {
            ui.replace(document.querySelector("#databases"), result.databases.map((item) => {
              const choose = ui.node("button", null, { class: "card stack" });
              choose.append(ui.node("strong", item.name), ui.node("span", localized("{size} bytes - {tables} tables", { size: item.size, tables: item.tables }), { class: "muted small" }));
              choose.onclick = () => { database.value = item.name; database.oninput(); };
              return choose;
            }));
          } else ui.replace(document.querySelector("#tables"), result.tables.map((table) => {
            const choose = ui.node("button", table);
            choose.onclick = () => {
              const current = generation;
              if (!sql.value.trim()) sql.value = `SELECT * FROM "${table.replaceAll('"', '""')}" LIMIT 100`;
              void ui.run(choose, () => YuOsApp.call("schema", { database: result.database, table }),
                (value) => { if (current === generation) output(value); }, notice);
            };
            return choose;
          }));
        }, notice);
      };
      document.querySelector("#db-actions").append(button);
    }
  }
  ui.allTools(document.querySelector("#more"), app, output);
});
