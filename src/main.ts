import "./styles.css";
import "./skins/sons.css";
import "./skins/art.css";
import App from "./App.svelte";
import { mount } from "svelte";

const target = document.getElementById("app");
if (!target) {
    throw new Error("Missing #app target element");
}

const app = mount(App, {
    target
});

export default app;
