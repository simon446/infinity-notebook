# New things 🧪

A claim with a footnote.[^one] And another.[^two]

<details>
<summary>Spoiler: who gets the last slice?</summary>

Whoever does the dishes.

</details>

```sketch
r 2 2 20 10
e 40 8 8 5
l 2 16 50 16
p 60,2 10,10 -10,0 0,-10
s 80,4 4,6 6,-4 6,8
t 4 22 a box, a round and a pen
```

```python run
people = slider(1, 12, 4)
hungry = checkbox(True)
name = text("Ada")
show("slices:", people * 3)
table([["who", "slices"], [name, people * 3]])
```

With {people} people we need {people * 3} slices, and {oops} fails.

```python run hide
bars([3, 5, 2])
```

[^one]: The first note, which is long enough to run on to a second line of the page when it is written out in full here.
[^two]: The second.
