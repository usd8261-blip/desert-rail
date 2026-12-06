layout(location = 0) in vec3 position;

void main() {
    gl_Position = vec4(sun_projection(position), 1.0);
}
