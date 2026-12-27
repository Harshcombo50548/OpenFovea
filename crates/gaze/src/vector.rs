pub type Vector = [f64; 3];

pub fn add(a: Vector, b: Vector) -> Vector {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn scale(a: Vector, by: f64) -> Vector {
    a.map(|part| part * by)
}

pub fn subtract(a: Vector, b: Vector) -> Vector {
    add(a, scale(b, -1.0))
}

pub fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: Vector, b: Vector) -> Vector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn unit(a: Vector) -> Vector {
    scale(a, 1.0 / dot(a, a).sqrt())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axes(pub [Vector; 3]);

impl Axes {
    pub fn measure(&self, direction: Vector) -> Vector {
        self.0.map(|axis| dot(axis, direction))
    }

    pub fn direction(&self, [x, y, z]: Vector) -> Vector {
        let [along_x, along_y, along_z] = self.0;
        add(add(scale(along_x, x), scale(along_y, y)), scale(along_z, z))
    }
}
