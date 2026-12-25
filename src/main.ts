import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-sans/600.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/600.css";
import "@fontsource/space-grotesk/700.css";
import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { fakeApi } from "./lib/fake";
import { tauriApi } from "./lib/tauri";

const api = "__TAURI_INTERNALS__" in window ? tauriApi : fakeApi();

export default mount(App, { target: document.getElementById("app")!, props: { api } });
