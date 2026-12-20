import { mount } from 'svelte';
import App from './App.svelte';
import './style.css';
import './design.css';
import './controls/controls.css';
import './premium.css';
import './workspace.css';
import './motion.css';
mount(App, { target: document.getElementById('app')! });
