import sys
sys.path.insert(0, "/root/sonartest")
import sonar774

r = sonar774.run(name="RustTeru", host="voltraz.xyz", port=25565,
                 max_ticks=40, block_h=0.5)
for t, tag, kw in r["events"]:
    print(f"[{t:6.2f}] {tag} {kw if kw else ''}")
print("RESULT:", r["ok"], "reached:", r["reached"],
      "plat:", r["platform_y"], "dyn:", r["dyn_y"])
